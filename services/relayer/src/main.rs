use koy_relayer::{chain, router, store::Store, Relayer};
use std::sync::Arc;

fn var(k: &str) -> Result<String, String> { std::env::var(k).ok().filter(|s| !s.trim().is_empty()).map(|s| s.trim().to_owned()).ok_or(format!("{k} is required")) }
fn num<T: std::str::FromStr>(k: &str, default: T) -> Result<T, String> { match var(k) { Ok(v) => v.parse().map_err(|_| format!("{k} is not a number")), Err(_) => Ok(default) } }

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt().json().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    let secret = var("RELAYER_AUTH_SECRET")?;
    if secret.len() < 32 { return Err("RELAYER_AUTH_SECRET must be at least 32 characters".into()); }
    let chain_id = num("EVM_CHAIN_ID", 84532)?;
    if chain_id != 84532 { return Err("KOY v0.1 only relays to Base Sepolia (84532)".into()); }
    let store = Arc::new(Store::open(&var("RELAYER_DB").unwrap_or("relayer.db".into()))?);
    let cfg = chain::Config {
        rpc_url: var("EVM_RPC_URL")?, chain_id,
        attestations: var("ATTESTATION_REGISTRY_ADDRESS")?.parse()?,
        members: var("MEMBERS_ADDRESS").ok().map(|a| a.parse()).transpose()?,
        attester: var("ATTESTER_PUBLIC_KEY")?.parse()?, key: var("RELAYER_PRIVATE_KEY")?,
        max_gas: num("RELAYER_MAX_GAS", 15_000_000)?, max_fee_wei: num("RELAYER_MAX_FEE_WEI", 2_000_000_000)?, daily_budget_wei: num("RELAYER_DAILY_BUDGET_WEI", 2_000_000_000_000_000)?,
    };
    tokio::spawn(chain::connect(cfg, store.clone()).await?.run());
    let bind = var("BIND").unwrap_or("127.0.0.1:8090".into());
    let l = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!(bind, "KOY relayer ready");
    axum::serve(l, router(Relayer { store, secret: Arc::new(secret.into_bytes()) })).with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; }).await?;
    Ok(())
}
