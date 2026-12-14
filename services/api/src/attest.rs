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
}

/// Order is part of the onchain encoding (see KoyAttestations.sol). Append only.
pub const KINDS: [&str; 6] = ["CONTACT_REVEALED", "REFUND_CONFIRMED", "UNRESOLVED_REQUEST", "GOODS_COMPLETED", "SERVICE_COMPLETED", "REVIEW_RECEIVED"];

pub struct Attester {
    signer: PrivateKeySigner,
    domain: Eip712Domain,
}
impl Attester {
    pub fn new(key: &str, contract: &str, chain_id: u64) -> Result<Self, String> {
        let signer = key.parse().map_err(|_| "ATTESTER_PRIVATE_KEY is invalid".to_string())?;
        let contract: Address = contract.parse().map_err(|_| "ATTESTATION_REGISTRY_ADDRESS is invalid".to_string())?;
        Ok(Self { signer, domain: eip712_domain! { name: "KOY", version: "1", chain_id: chain_id, verifying_contract: contract, } })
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

/// Sends queued attestations and follows them to confirmation. Delivery is
/// at-least-once; the relayer and the contract both deduplicate by uid.
pub async fn relay(db: &PgPool, cfg: &Config, http: &reqwest::Client) -> sqlx::Result<()> {
    let (Some(attester), Some((url, secret))) = (&cfg.attester, &cfg.relayer) else { return Ok(()) };
    let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT uid, subject_id, kind, created_at FROM reputation_events WHERE relay_status IN ('QUEUED','SENT') AND next_try_at <= $1 ORDER BY created_at LIMIT 20",
    )
    .bind(util::now())
    .fetch_all(db)
    .await?;
    for (uid, subject, kind, at) in rows {
        let subject = cfg.commitment("subject", &subject);
        let k = KINDS.iter().position(|x| *x == kind).unwrap_or(0) as u8;
        let Some(sig) = attester.sign(&uid, &subject, k, at) else { continue };
        let body = json!({ "kind": "attest", "id": uid, "subject": subject, "eventKind": k, "issuedAt": at, "signature": sig }).to_string();
        let ts = util::now();
        let mac = util::hex(&util::hmac(secret, &format!("{ts}.{body}")));
        let res = http.post(format!("{url}/jobs")).header("x-koy-timestamp", ts).header("x-koy-signature", mac).header("content-type", "application/json").body(body).send().await;
        let (status, tx) = match res {
            Ok(r) if r.status().is_success() => {
                let v: serde_json::Value = r.json().await.unwrap_or_default();
                let s = match v["status"].as_str() { Some("CONFIRMED") => "CONFIRMED", Some("FAILED") => "FAILED", _ => "SENT" };
                (s, v["txHash"].as_str().map(str::to_owned))
            }
            Ok(r) => { tracing::warn!(status = %r.status(), "relayer refused job"); ("QUEUED", None) }
            Err(e) => { tracing::warn!(error = %e.without_url(), "relayer unreachable"); ("QUEUED", None) }
        };
        sqlx::query("UPDATE reputation_events SET relay_status=$2, tx_hash=COALESCE($3,tx_hash), attempts=attempts+1, next_try_at=$4 + LEAST(600, 5 * (attempts+1)) WHERE uid=$1")
            .bind(&uid).bind(status).bind(tx).bind(util::now())
            .execute(db)
            .await?;
    }
    Ok(())
}
