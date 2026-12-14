//! Reputation facts. They are written to the outbox in the same transaction as the
//! business change, so neither party can choose to leave one out. The relayer
//! submits them; this service only signs.
use crate::{config::Config, util};
use alloy::{
    primitives::{Address, B256},
    signers::{local::PrivateKeySigner, SignerSync},
    sol,
    sol_types::{eip712_domain, Eip712Domain},
};
use serde_json::json;
use sqlx::{PgConnection, PgPool};

sol! {
    struct Attestation { bytes32 uid; bytes32 subject; uint8 kind; uint64 issuedAt; }
    struct Member { bytes32 memberKey; uint256 commitment; }
}

/// Order is part of the onchain encoding (see KoyAttestations.sol). Append only.
pub const KINDS: [&str; 6] = ["CONTACT_REVEALED", "REFUND_CONFIRMED", "UNRESOLVED_REQUEST", "GOODS_COMPLETED", "SERVICE_COMPLETED", "REVIEW_RECEIVED"];

pub struct Attester {
    signer: PrivateKeySigner,
    domain: Eip712Domain,
    pub chain_id: u64,
    pub members: Option<Address>,
}
impl Attester {
    pub fn new(key: &str, contract: &str, members: Option<&str>, chain_id: u64) -> Result<Self, String> {
        let signer = key.parse().map_err(|_| "ATTESTER_PRIVATE_KEY is invalid".to_string())?;
        let contract: Address = contract.parse().map_err(|_| "ATTESTATION_REGISTRY_ADDRESS is invalid".to_string())?;
        let members = members.map(str::parse).transpose().map_err(|_| "MEMBERS_ADDRESS is invalid".to_string())?;
        Ok(Self { signer, chain_id, members, domain: eip712_domain! { name: "KOY", version: "1", chain_id: chain_id, verifying_contract: contract, } })
    }
    fn sign_member(&self, key: &str, commitment: &str) -> Option<String> {
        let domain = eip712_domain! { name: "KOY Members", version: "1", chain_id: self.chain_id, verifying_contract: self.members?, };
        let m = Member { memberKey: B256::from(util::unhex::<32>(key)?), commitment: commitment.parse().ok()? };
        Some(util::hex(&self.signer.sign_typed_data_sync(&m, &domain).ok()?.as_bytes()))
    }
    pub fn sign(&self, uid: &str, subject: &str, kind: u8, issued_at: i64) -> Option<String> {
        let a = Attestation {
            uid: B256::from(util::unhex::<32>(uid)?),
            subject: B256::from(util::unhex::<32>(subject)?),
            kind,
            issuedAt: issued_at as u64,
        };
        Some(util::hex(&self.signer.sign_typed_data_sync(&a, &self.domain).ok()?.as_bytes()))
    }
}

/// Records a fact once per (kind, source event, subject).
pub async fn record(db: &mut PgConnection, cfg: &Config, kind: &'static str, source: &str, subject: &str) -> sqlx::Result<()> {
    debug_assert!(KINDS.contains(&kind));
    let uid = cfg.commitment("event", &format!("{kind}|{source}|{subject}"));
    sqlx::query("INSERT INTO reputation_events (uid, subject_id, kind, mode, created_at) VALUES ($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING")
        .bind(uid).bind(subject).bind(kind).bind(cfg.provider.mode()).bind(util::now())
        .execute(db)
        .await?;
    Ok(())
}

struct Delivery { status: &'static str, tx: Option<String>, block: Option<i64> }

/// Posts one typed job. At-least-once: relayer and contracts deduplicate by id.
async fn deliver(cfg: &Config, http: &reqwest::Client, body: String) -> Delivery {
    let queued = Delivery { status: "QUEUED", tx: None, block: None };
    let Some((url, secret)) = &cfg.relayer else { return queued };
    let ts = util::now();
    let mac = util::hex(&util::hmac(secret, &format!("{ts}.{body}")));
    match http.post(format!("{url}/jobs")).header("x-koy-timestamp", ts).header("x-koy-signature", mac).header("content-type", "application/json").body(body).send().await {
        Ok(r) if r.status().is_success() => {
            let v: serde_json::Value = r.json().await.unwrap_or_default();
            let status = match v["status"].as_str() { Some("CONFIRMED") => "CONFIRMED", Some("FAILED") => "FAILED", _ => "SENT" };
            Delivery { status, tx: v["txHash"].as_str().map(str::to_owned), block: v["block"].as_i64() }
        }
        Ok(r) => { tracing::warn!(status = %r.status(), "relayer refused job"); queued }
        Err(e) => { tracing::warn!(error = %e.without_url(), "relayer unreachable"); queued }
    }
}

/// Drains the outbox and follows each job to confirmation.
pub async fn relay(db: &PgPool, cfg: &Config, http: &reqwest::Client) -> sqlx::Result<()> {
    let (Some(attester), Some(_)) = (&cfg.attester, &cfg.relayer) else { return Ok(()) };
    let facts: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT uid, subject_id, kind, created_at FROM reputation_events WHERE relay_status IN ('QUEUED','SENT') AND next_try_at <= $1 AND mode=$2 ORDER BY created_at LIMIT 20",
    ).bind(util::now()).bind(cfg.provider.mode()).fetch_all(db).await?;
    for (uid, subject, kind, at) in facts {
        let subject = cfg.commitment("subject", &subject);
        let k = KINDS.iter().position(|x| *x == kind).unwrap_or(0) as u8;
        let Some(sig) = attester.sign(&uid, &subject, k, at) else { continue };
        let d = deliver(cfg, http, json!({ "kind": "attest", "id": uid, "subject": subject, "eventKind": k, "issuedAt": at, "signature": sig }).to_string()).await;
        sqlx::query("UPDATE reputation_events SET relay_status=$2, tx_hash=COALESCE($3,tx_hash), attempts=attempts+1, next_try_at=$4 + LEAST(600, 5 * (attempts+1)) WHERE uid=$1")
            .bind(&uid).bind(d.status).bind(d.tx).bind(util::now()).execute(db).await?;
    }
    let members: Vec<(String, String)> = sqlx::query_as("SELECT account_id, commitment FROM members WHERE relay_status IN ('QUEUED','SENT') AND next_try_at <= $1 ORDER BY created_at LIMIT 20").bind(util::now()).fetch_all(db).await?;
    for (account, commitment) in members {
        let key = cfg.commitment("member", &account);
        let Some(sig) = attester.sign_member(&key, &commitment) else { continue };
        let d = deliver(cfg, http, json!({ "kind": "add_member", "id": key, "commitment": commitment, "signature": sig }).to_string()).await;
        sqlx::query("UPDATE members SET relay_status=$2, tx_hash=COALESCE($3,tx_hash), block=$5, attempts=attempts+1, next_try_at=$4 + LEAST(600, 5 * (attempts+1)) WHERE account_id=$1")
            .bind(&account).bind(d.status).bind(d.tx).bind(util::now()).bind(d.block).execute(db).await?;
    }
    let endorsements: Vec<(String, String)> = sqlx::query_as("SELECT nullifier, job FROM endorsements WHERE relay_status IN ('QUEUED','SENT') AND next_try_at <= $1 ORDER BY created_at LIMIT 20").bind(util::now()).fetch_all(db).await?;
    for (nullifier, job) in endorsements {
        let d = deliver(cfg, http, job).await;
        sqlx::query("UPDATE endorsements SET relay_status=$2, tx_hash=COALESCE($3,tx_hash), attempts=attempts+1, next_try_at=$4 + LEAST(600, 5 * (attempts+1)) WHERE nullifier=$1")
            .bind(&nullifier).bind(d.status).bind(d.tx).bind(util::now()).execute(db).await?;
    }
    Ok(())
}
