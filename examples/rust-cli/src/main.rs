//! KOY_API_URL=... KOY_API_KEY=koysk_... koy-cli 15000 "Pedido 1042" pedido-1042
use serde_json::{json, Value};
use std::{env, error::Error, thread::sleep, time::Duration};

fn main() -> Result<(), Box<dyn Error>> {
    let (api, key) = (env::var("KOY_API_URL")?, env::var("KOY_API_KEY")?);
    let args: Vec<String> = env::args().skip(1).collect();
    let [centavos, concept, order] = args.as_slice() else { return Err("usage: koy-cli CENTAVOS CONCEPT ORDER_ID".into()) };
    let http = reqwest::blocking::Client::builder().timeout(Duration::from_secs(20)).build()?;
    let mut p: Value = http.post(format!("{api}/payments")).bearer_auth(&key).header("Idempotency-Key", order)
        .json(&json!({ "amountCentavos": centavos.parse::<i64>()?, "concept": concept })).send()?.error_for_status()?.json()?;
    println!("QR: {}", p["qrString"].as_str().unwrap_or("(no disponible)"));
    let url = format!("{api}/payments/{}", p["id"].as_str().ok_or("no id")?);
    while matches!(p["status"].as_str(), Some("CREATED" | "PENDING")) {
        sleep(Duration::from_secs(2));
        p = http.get(&url).bearer_auth(&key).send()?.error_for_status()?.json()?;
    }
    println!("{} (modo {})", p["status"].as_str().unwrap_or("?"), p["mode"].as_str().unwrap_or("?"));
    Ok(())
}
