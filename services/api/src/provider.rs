//! Payment provider boundary. `Pey` talks to the documented API (OpenAPI
//! 2026-10-20); `Demo` never leaves the process and is labelled everywhere.
use crate::util;
use axum::http::HeaderMap;
use koy_core::money;
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::{json, value::RawValue};
use standardwebhooks::Webhook;
use std::{collections::HashMap, time::Duration};

pub enum Provider {
    Pey { http: reqwest::Client, url: String, key: String, webhook: Webhook },
    Demo { webhook: Webhook },
}

#[derive(Debug)]
pub enum ProviderError {
    /// The provider answered and refused.
    Rejected(String),
    /// Timeout, network or 5xx: we do not know what happened.
    Unknown(String),
}
type R<T> = Result<T, ProviderError>;

pub struct ChargeRequest<'a> {
    pub payment_id: &'a str,
    pub amount_centavos: i64,
    pub concept: &'a str,
    pub num_ref: &'a str,
    pub expires_in: i64,
    pub recipient: Option<&'a str>,
}
pub struct Charge {
    pub id: String,
    pub qr_string: String,
}
pub struct Recipient {
    pub id: String,
    pub status: String,
    pub error: Option<String>,
}

/// A settlement reported by the provider.
#[derive(Debug, Clone)]
pub struct Settled {
    pub charge_id: String,
    /// Our payment id echoed back in the metadata.
    pub payment_hint: Option<String>,
    pub transaction_id: String,
    pub amount_centavos: i64,
    pub currency: String,
    pub recipient: Option<Option<String>>,
    pub paid_at: i64,
    /// Used only to derive the enrollment nullifier. Never stored or logged.
    pub payer_clabe: Option<String>,
}
pub enum Event {
    Paid(Settled),
    RecipientActive(String),
    Ignored,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Metadata {
    clabe: Option<String>,
    external_metadata: HashMap<String, String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QrPaid {
    amount: Box<RawValue>,
    bank_account_id: Option<String>,
    codi_qr_id: String,
    date_paid: i64,
    transaction_id: String,
    metadata: Option<Metadata>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transaction {
    id: String,
    status: String,
    amount: Box<RawValue>,
    currency: String,
    date_paid: Option<i64>,
    metadata: Option<Metadata>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Transaction>,
    next_token: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QrCreated {
    id: String,
    qr_string: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    id: String,
    codi_status: String,
    error_message: Option<String>,
}

const PAYMENT_KEY: &str = "koy_payment_id";

impl Provider {
    pub fn pey(url: String, key: String, webhook_secret: &str) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        let webhook = Webhook::new(webhook_secret).map_err(|_| "PEY_WEBHOOK_SECRET is not a valid whsec_ secret".to_string())?;
        Ok(Self::Pey { http, url: url.trim_end_matches('/').to_owned(), key, webhook })
    }
    pub fn demo() -> Self {
        let webhook = Webhook::from_bytes(util::secret("demo").into_bytes()).expect("raw bytes are a valid secret");
        Self::Demo { webhook }
    }
    pub fn mode(&self) -> &'static str {
        match self {
            Self::Pey { .. } => "live",
            Self::Demo { .. } => "demo",
        }
    }

    async fn call<T: serde::de::DeserializeOwned>(&self, req: impl FnOnce(&reqwest::Client, &str) -> reqwest::RequestBuilder) -> R<T> {
        let Self::Pey { http, url, key, .. } = self else {
            return Err(ProviderError::Rejected("demo provider has no remote API".into()));
        };
        let res = req(http, url).bearer_auth(key).send().await.map_err(|e| ProviderError::Unknown(e.without_url().to_string()))?;
        let status = res.status();
        let body = res.text().await.map_err(|e| ProviderError::Unknown(e.without_url().to_string()))?;
        if status.is_success() {
            return serde_json::from_str(&body).map_err(|e| ProviderError::Unknown(format!("unexpected response: {e}")));
        }
        // Keep only the machine-readable type; messages may echo personal data.
        let kind = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v["error"]["type"].as_str().map(str::to_owned))
            .unwrap_or_else(|| "UNKNOWN".into());
        let msg = format!("{} {kind}", status.as_u16());
        Err(if status.is_client_error() && status != StatusCode::REQUEST_TIMEOUT { ProviderError::Rejected(msg) } else { ProviderError::Unknown(msg) })
    }

    pub async fn create_charge(&self, c: ChargeRequest<'_>) -> R<Charge> {
        if let Self::Demo { .. } = self {
            let id = util::id("demo");
            // Deliberately not a CoDi payload: no banking app can read it.
            return Ok(Charge { qr_string: format!("KOY-DEMO-SIN-VALOR:{id}"), id });
        }
        let amount = RawValue::from_string(money::centavos_to_pesos(c.amount_centavos)).map_err(|e| ProviderError::Rejected(e.to_string()))?;
        #[derive(serde::Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            amount: Box<RawValue>,
            concept: &'a str,
            expiration: i64,
            num_ref: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            bank_account_id: Option<&'a str>,
            metadata: serde_json::Value,
        }
        let body = Body {
            amount,
            concept: c.concept,
            expiration: c.expires_in,
            num_ref: c.num_ref,
            bank_account_id: c.recipient,
            metadata: json!({ PAYMENT_KEY: c.payment_id }),
        };
        let r: QrCreated = self.call(|h, u| h.post(format!("{u}/codi/qr")).json(&body)).await?;
        Ok(Charge { id: r.id, qr_string: r.qr_string })
    }

    /// Settled transactions of one charge, straight from the provider.
    pub async fn settlements(&self, charge_id: &str) -> R<Vec<Settled>> {
        if let Self::Demo { .. } = self {
            return Ok(vec![]);
        }
        let mut out = vec![];
        let mut token: Option<String> = None;
        for _ in 0..10 {
            let page: Page = self
                .call(|h, u| {
                    let r = h.get(format!("{u}/transaction/codi/qr/{charge_id}"));
                    match &token { Some(t) => r.query(&[("nextToken", t)]), None => r }
                })
                .await?;
            for t in page.items.into_iter().filter(|t| t.status == "PAID") {
                let meta = t.metadata.unwrap_or_default();
                out.push(Settled {
                    charge_id: charge_id.to_owned(),
                    payment_hint: meta.external_metadata.get(PAYMENT_KEY).cloned(),
                    transaction_id: t.id,
                    amount_centavos: exact(&t.amount)?,
                    currency: t.currency,
                    recipient: None, // not part of this response
                    paid_at: t.date_paid.unwrap_or_else(util::now),
                    payer_clabe: meta.clabe,
                });
            }
            token = page.next_token;
            if token.is_none() {
                break;
            }
        }
        out.reverse(); // newest first -> oldest first
        Ok(out)
    }

    pub async fn register_recipient(&self, name: &str, clabe: &str, business: bool) -> R<Recipient> {
        if let Self::Demo { .. } = self {
            return Ok(Recipient { id: util::id("demoacct"), status: "ACTIVE".into(), error: None });
        }
        let body = json!({ "alias": "KOY", "name": name, "clabe": clabe, "entity": if business { "BUSINESS" } else { "PERSON" } });
        let a: Account = self.call(|h, u| h.post(format!("{u}/bank-account")).json(&body)).await?;
        Ok(Recipient { id: a.id, status: a.codi_status, error: a.error_message })
    }
    pub async fn recipient(&self, id: &str) -> R<Recipient> {
        if let Self::Demo { .. } = self {
            return Ok(Recipient { id: id.into(), status: "ACTIVE".into(), error: None });
        }
        let a: Account = self.call(|h, u| h.get(format!("{u}/bank-account/{id}"))).await?;
        Ok(Recipient { id: a.id, status: a.codi_status, error: a.error_message })
    }

    /// Verifies the Standard Webhooks signature and timestamp (5 min tolerance)
    /// over the raw body, then parses it.
    pub fn verify_webhook(&self, body: &[u8], headers: &HeaderMap) -> Result<Event, &'static str> {
        let (Self::Pey { webhook, .. } | Self::Demo { webhook }) = self;
        webhook.verify(body, headers).map_err(|_| "signature")?;
        #[derive(Deserialize)]
        struct Kind { r#type: String }
        let kind: Kind = serde_json::from_slice(body).map_err(|_| "payload")?;
        match kind.r#type.as_str() {
            "codi.qr.payment_received" => {
                let p: QrPaid = serde_json::from_slice(body).map_err(|_| "payload")?;
                let meta = p.metadata.unwrap_or_default();
                Ok(Event::Paid(Settled {
                    charge_id: p.codi_qr_id,
                    payment_hint: meta.external_metadata.get(PAYMENT_KEY).cloned(),
                    transaction_id: p.transaction_id,
                    amount_centavos: money::pesos_to_centavos(p.amount.get()).map_err(|_| "amount")?,
                    currency: "MXN".into(), // documented: amounts are always MXN
                    recipient: Some(p.bank_account_id),
                    paid_at: p.date_paid,
                    payer_clabe: meta.clabe,
                }))
            }
            "bank.account.updated" => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase")]
                struct Updated { bank_account_id: String, codi_status: String }
                let u: Updated = serde_json::from_slice(body).map_err(|_| "payload")?;
                Ok(if u.codi_status == "ACTIVE" { Event::RecipientActive(u.bank_account_id) } else { Event::Ignored })
            }
            _ => Ok(Event::Ignored),
        }
    }

    /// Demo only: a signed event that goes through the same path as a real one.
    pub fn demo_event(&self, body: &str) -> Option<HeaderMap> {
        let Self::Demo { webhook } = self else { return None };
        let (id, ts) = (util::id("msg"), util::now());
        let sig = webhook.sign(&id, ts, body.as_bytes()).ok()?;
        let mut h = HeaderMap::new();
        h.insert("webhook-id", id.parse().ok()?);
        h.insert("webhook-timestamp", ts.to_string().parse().ok()?);
        h.insert("webhook-signature", sig.parse().ok()?);
        Some(h)
    }
}

fn exact(raw: &RawValue) -> R<i64> {
    money::pesos_to_centavos(raw.get()).map_err(|e| ProviderError::Unknown(e.to_string()))
}
