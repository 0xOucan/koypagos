use crate::{attest::Attester, provider::Provider, util};
use std::sync::Arc;

pub struct Config {
    pub bind: String,
    pub database_url: String,
    pub provider: Provider,
    /// Pey account used for enrollment charges and operator-owned merchants.
    /// `None` = the CoDi account linked to the API key.
    pub operator_recipient: Option<String>,
    /// KOY account ids owned by the operator. Only these may collect into the
    /// operator's bank account; everyone else must register their own CLABE.
    pub operator_accounts: Vec<String>,
    /// Public trial with real money: no charge above this amount, and only
    /// operator accounts may collect. None = no limit.
    pub trial_limit_centavos: Option<i64>,
    pub enrollment_centavos: i64,
    pub issuer_secret: Vec<u8>,
    pub attester: Option<Attester>,
    pub relayer: Option<(String, Vec<u8>)>,
    pub trust_proxy: bool,
}

fn var(k: &str) -> Option<String> {
    std::env::var(k).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}
fn need(k: &str) -> Result<String, String> {
    var(k).ok_or_else(|| format!("{k} is required"))
}

impl Config {
    pub fn from_env() -> Result<Arc<Self>, String> {
        // No default on purpose: demo must never be reached by forgetting a variable.
        let provider = match need("PAYMENT_MODE")?.as_str() {
            "live" => Provider::pey(
                var("PEY_API_URL").unwrap_or("https://api.pey.mx".into()),
                need("PEY_API_KEY")?,
                &need("PEY_WEBHOOK_SECRET")?,
            )?,
            "demo" => Provider::demo(),
            other => return Err(format!("PAYMENT_MODE must be live or demo, got {other}")),
        };
        let issuer_secret = need("IDENTITY_ISSUER_SECRET")?.into_bytes();
        if issuer_secret.len() < 32 {
            return Err("IDENTITY_ISSUER_SECRET must be at least 32 characters".into());
        }
        let attester = match (var("ATTESTER_PRIVATE_KEY"), var("ATTESTATION_REGISTRY_ADDRESS")) {
            (Some(k), Some(a)) => Some(Attester::new(&k, &a, var("MEMBERS_ADDRESS").as_deref(), var("EVM_CHAIN_ID").and_then(|c| c.parse().ok()).unwrap_or(84532))?),
            _ => None,
        };
        let relayer = match (var("RELAYER_INTERNAL_URL"), var("RELAYER_AUTH_SECRET")) {
            (Some(u), Some(s)) if s.len() >= 32 => Some((u.trim_end_matches('/').to_owned(), s.into_bytes())),
            (Some(_), _) => return Err("RELAYER_AUTH_SECRET must be at least 32 characters".into()),
            _ => None,
        };
        Ok(Arc::new(Self {
            bind: var("BIND").unwrap_or("127.0.0.1:8080".into()),
            database_url: need("DATABASE_URL")?,
            provider,
            operator_recipient: var("PEY_BANK_ACCOUNT_ID"),
            operator_accounts: var("OPERATOR_ACCOUNTS").map(|s| s.split(',').map(|x| x.trim().to_owned()).collect()).unwrap_or_default(),
            trial_limit_centavos: match var("TRIAL_LIMIT_CENTAVOS") {
                None => None,
                // A typo must not silently lift the limit.
                Some(s) => Some(s.parse().ok().filter(|c| *c > 0).ok_or("TRIAL_LIMIT_CENTAVOS must be a positive integer")?),
            },
            enrollment_centavos: var("ENROLLMENT_CENTAVOS").and_then(|s| s.parse().ok()).filter(|c| *c > 0).unwrap_or(1),
            issuer_secret,
            attester,
            relayer,
            trust_proxy: var("TRUST_PROXY").as_deref() == Some("true"),
        }))
    }
    /// Keyed, domain-separated pseudonymous commitment.
    pub fn commitment(&self, domain: &str, value: &str) -> String {
        util::hex(&util::hmac(&self.issuer_secret, &format!("koy/{domain}/v1|{value}")))
    }
}
