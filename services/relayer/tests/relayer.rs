//! Runs against a local Anvil with the real contract bytecode (needs foundry).
use alloy::{primitives::{Address, B256}, signers::{local::PrivateKeySigner, SignerSync}, sol, sol_types::eip712_domain};
use hmac::Mac;
use koy_relayer::{chain, router, signature, store::Store, Relayer};
use serde_json::{json, Value};
use std::{process::{Child, Command, Stdio}, sync::Arc, time::Duration};

sol! { struct Attestation { bytes32 uid; bytes32 subject; uint8 kind; uint64 issuedAt; } }

const SECRET: &[u8] = b"0123456789012345678901234567890123456789";
// Anvil's public development keys.
const DEPLOYER: &str = "0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80";
const RELAYER: &str = "0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d";
const ATTESTER: &str = "0x5de4111afa1a4b94908f83103eb1f1706367c2e68ca870fc3fb9a804cdab365a";

struct Anvil(Child, String);
impl Drop for Anvil { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
fn free_port() -> u16 { std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port() }
async fn anvil(port: u16) -> Anvil {
    let c = Command::new("anvil").args(["--port", &port.to_string(), "--chain-id", "84532", "--silent"]).stdout(Stdio::null()).spawn().expect("anvil installed");
    for _ in 0..50 { if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() { break; } tokio::time::sleep(Duration::from_millis(100)).await; }
    Anvil(c, format!("http://127.0.0.1:{port}"))
}
fn addr(k: &str) -> Address { k.parse::<PrivateKeySigner>().unwrap().address() }
fn deploy(rpc: &str) -> Address {
    let out = Command::new("forge").current_dir("../../contracts").args(["create", "src/KoyAttestations.sol:KoyAttestations", "--broadcast", "--json", "--rpc-url", rpc, "--private-key", DEPLOYER, "--constructor-args", &addr(DEPLOYER).to_string(), &addr(ATTESTER).to_string()]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let v: Value = serde_json::from_str(&text[text.find('{').unwrap_or_else(|| panic!("{}", String::from_utf8_lossy(&out.stderr)))..]).unwrap();
    v["deployedTo"].as_str().unwrap().parse().unwrap()
}
fn job(contract: Address, n: u8, signer: &str) -> Value {
    let (uid, subject) = (B256::repeat_byte(n), B256::repeat_byte(0xAA));
    let d = eip712_domain! { name: "KOY", version: "1", chain_id: 84532, verifying_contract: contract, };
    let sig = signer.parse::<PrivateKeySigner>().unwrap().sign_typed_data_sync(&Attestation { uid, subject, kind: 4, issuedAt: 1_700_000_000 }, &d).unwrap();
    // Same wire format as services/api/src/attest.rs: hex without 0x.
    json!({ "kind": "attest", "id": alloy::hex::encode(uid), "subject": alloy::hex::encode(subject), "eventKind": 4, "issuedAt": 1_700_000_000, "signature": alloy::hex::encode(sig.as_bytes()) })
}
fn config(rpc: &str, contract: Address) -> chain::Config {
    chain::Config { rpc_url: rpc.into(), chain_id: 84532, attestations: contract, members: None, attester: addr(ATTESTER), key: RELAYER.into(), max_gas: 1_000_000, max_fee_wei: 10_000_000_000, daily_budget_wei: 10u128.pow(18) }
}
async fn post(url: &str, body: &str, secret: &[u8], skew: i64) -> (u16, Value) {
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 + skew;
    let mac = alloy::hex::encode(signature(secret, ts, body.as_bytes()).finalize().into_bytes());
    let r = reqwest::Client::new().post(format!("{url}/jobs")).header("x-koy-timestamp", ts).header("x-koy-signature", mac).body(body.to_owned()).send().await.unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or_default())
}
async fn serve(store: Arc<Store>) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, router(Relayer { store, secret: Arc::new(SECRET.to_vec()) })).await.unwrap() });
    url
}
/// Steps the worker with a synthetic clock until the job leaves the queue.
async fn drive(w: &chain::Worker<impl alloy::providers::Provider>, s: &Store, id: &str, mut now: i64) -> koy_relayer::store::Status {
    for _ in 0..20 {
        w.step(now).await.unwrap();
        let st = s.get(id).unwrap().unwrap();
        if matches!(st.status.as_str(), "CONFIRMED" | "FAILED") { return st; }
        now += 30;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("stuck: {:?}", s.get(id))
}
fn jid(n: u8) -> String { format!("a-{}", alloy::hex::encode(B256::repeat_byte(n))) }

#[tokio::test]
async fn only_authentic_known_jobs_are_accepted_once() {
    let store = Arc::new(Store::open(":memory:").unwrap());
    let url = serve(store.clone()).await;
    let j = job(Address::repeat_byte(1), 1, ATTESTER);
    let body = j.to_string();
    assert_eq!(post(&url, &body, b"wrong secret wrong secret wrong secret", 0).await.0, 401);
    assert_eq!(post(&url, &body, SECRET, -600).await.0, 401);
    // No generic transactions: unknown kinds and extra fields are refused.
    for bad in [json!({ "kind": "call", "to": "0x00", "data": "0x" }), { let mut x = j.clone(); x["to"] = json!("0x01"); x }, { let mut x = j.clone(); x["eventKind"] = json!(9); x }] {
        assert_eq!(post(&url, &bad.to_string(), SECRET, 0).await.0, 400, "{bad}");
    }
    let (s, v) = post(&url, &body, SECRET, 0).await;
    assert_eq!((s, v["status"].as_str()), (200, Some("QUEUED")));
    assert_eq!(post(&url, &body, SECRET, 0).await.0, 200);
    assert_eq!(store.counts().unwrap()["QUEUED"], 1);
    let mut other = j.clone();
    other["issuedAt"] = json!(1);
    assert_eq!(post(&url, &other.to_string(), SECRET, 0).await.0, 409);
    assert_eq!(reqwest::get(format!("{url}/metrics")).await.unwrap().status(), 401);
    assert_eq!(reqwest::get(format!("{url}/healthz")).await.unwrap().status(), 200);
}

#[tokio::test]
async fn attestation_lands_once_and_bad_signatures_fail_without_gas() {
    let node = anvil(free_port()).await;
    let c = deploy(&node.1);
    let store = Arc::new(Store::open(":memory:").unwrap());
    let w = chain::connect(config(&node.1, c), store.clone()).await.unwrap_or_else(|e| panic!("{e}"));
    store.enqueue(&serde_json::from_value(job(c, 1, ATTESTER)).unwrap(), 1).unwrap();
    let st = drive(&w, &store, &jid(1), 1).await;
    assert_eq!(st.status, "CONFIRMED");
    assert!(st.block.is_some());
    // Signed by someone who is not the issuer: rejected in simulation.
    let spent = store.spent(0).unwrap();
    store.enqueue(&serde_json::from_value(job(c, 2, DEPLOYER)).unwrap(), 2).unwrap();
    let st = drive(&w, &store, &jid(2), 2).await;
    assert_eq!((st.status.as_str(), st.tx_hash), ("FAILED", None));
    assert_eq!(store.spent(0).unwrap(), spent);
    // A fresh database (lost state) recognizes work that is already onchain.
    let fresh = Arc::new(Store::open(":memory:").unwrap());
    let w = chain::connect(config(&node.1, c), fresh.clone()).await.unwrap_or_else(|e| panic!("{e}"));
    fresh.enqueue(&serde_json::from_value(job(c, 1, ATTESTER)).unwrap(), 1).unwrap();
    let st = drive(&w, &fresh, &jid(1), 1).await;
    assert_eq!((st.status.as_str(), st.tx_hash), ("CONFIRMED", None));
}

#[tokio::test]
async fn budget_gas_limit_and_rpc_outage() {
    let port = free_port();
    let node = anvil(port).await;
    let c = deploy(&node.1);
    let store = Arc::new(Store::open(":memory:").unwrap());
    store.enqueue(&serde_json::from_value(job(c, 1, ATTESTER)).unwrap(), 1).unwrap();
    let w = chain::connect(chain::Config { daily_budget_wei: 1, ..config(&node.1, c) }, store.clone()).await.unwrap_or_else(|e| panic!("{e}"));
    w.step(1).await.unwrap();
    let st = store.get(&jid(1)).unwrap().unwrap();
    assert_eq!((st.status.as_str(), st.error.as_deref()), ("QUEUED", Some("daily gas budget reached")));
    store.enqueue(&serde_json::from_value(job(c, 2, ATTESTER)).unwrap(), 1).unwrap();
    let w = chain::connect(chain::Config { max_gas: 30_000, ..config(&node.1, c) }, store.clone()).await.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(drive(&w, &store, &jid(2), 2).await.status, "FAILED");
    // Node down: the job waits; node back: it goes through.
    let w = chain::connect(config(&format!("http://127.0.0.1:{}", free_port()), c), store.clone()).await.unwrap_or_else(|e| panic!("{e}"));
    w.step(1000).await.unwrap();
    assert_eq!(store.get(&jid(1)).unwrap().unwrap().error.as_deref(), Some("rpc error"));
    let w = chain::connect(config(&node.1, c), store.clone()).await.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(drive(&w, &store, &jid(1), 2000).await.status, "CONFIRMED");
}
