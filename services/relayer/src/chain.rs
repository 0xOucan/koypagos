//! One worker, one signer, one transaction in flight. Slow but the nonce can never
//! race, which is the right trade for low-volume attestations.
use crate::{store::{Pending, Store}, Job};
use alloy::{
    eips::eip1559::Eip1559Estimation,
    network::{EthereumWallet, TransactionBuilder},
    primitives::{Address, Bytes, TxHash, B256},
    providers::{Provider, ProviderBuilder},
    rpc::types::TransactionRequest,
    signers::local::PrivateKeySigner,
    sol,
    sol_types::SolCall,
};
use std::{sync::Arc, time::Duration};

sol! {
    struct Attestation { bytes32 uid; bytes32 subject; uint8 kind; uint64 issuedAt; }
    function attest(Attestation a, bytes32 issuer, bytes signature) external;
    function factOf(bytes32 uid) external view returns (bytes32);
    function addMember(bytes32 memberKey, uint256 commitment, bytes32 issuer, bytes signature) external;
    function isRegistered(bytes32 memberKey) external view returns (bool);
    function endorse(bytes32 topic, uint256 root, uint256 nullifier, bytes proof) external;
    function isUsed(bytes32 topic, uint256 nullifier) external view returns (bool);
}

pub struct Config {
    pub rpc_url: String,
    pub chain_id: u64,
    pub attestations: Address,
    pub members: Option<Address>,
    /// Public key that signs facts and admissions (SLH-DSA). Only its signatures pass the contracts.
    pub attester: B256,
    pub key: String,
    pub max_gas: u64,
    pub max_fee_wei: u128,
    pub daily_budget_wei: u128,
}

pub enum Step { Idle, Progress, Wait }
enum Fail { /// The call can never succeed
    Final(String), /// RPC, fees or budget: try later
    Later(String) }

pub struct Worker<P> { p: P, from: Address, cfg: Config, store: Arc<Store> }

pub async fn connect(cfg: Config, store: Arc<Store>) -> Result<Worker<impl Provider>, String> {
    let signer: PrivateKeySigner = cfg.key.parse().map_err(|_| "RELAYER_PRIVATE_KEY is invalid")?;
    let from = signer.address();
    let url = cfg.rpc_url.parse().map_err(|_| "EVM_RPC_URL is invalid")?;
    let p = ProviderBuilder::new().disable_recommended_fillers().wallet(EthereumWallet::from(signer)).connect_http(url);
    Ok(Worker { p, from, cfg, store })
}

impl<P: Provider> Worker<P> {
    /// The only place where calls are built: a fixed target and selector per job type.
    fn call(&self, job: &Job) -> Result<(Address, Bytes), Fail> {
        let hex = |s: &str| alloy::hex::decode(s).map(Bytes::from).map_err(|_| Fail::Final("not hex".into()));
        let members = || self.cfg.members.ok_or_else(|| Fail::Final("members contract not configured".into()));
        Ok(match job {
            Job::Attest { id, subject, event_kind, issued_at, signature } => (self.cfg.attestations, attestCall {
                a: Attestation { uid: *id, subject: *subject, kind: *event_kind, issuedAt: *issued_at }, issuer: self.cfg.attester, signature: hex(signature)?,
            }.abi_encode().into()),
            Job::AddMember { id, commitment, signature } => (members()?, addMemberCall { memberKey: *id, commitment: *commitment, issuer: self.cfg.attester, signature: hex(signature)? }.abi_encode().into()),
            Job::Endorse { topic, root, nullifier, proof, .. } => (members()?, endorseCall { topic: *topic, root: *root, nullifier: *nullifier, proof: hex(proof)? }.abi_encode().into()),
        })
    }

    /// True if an earlier, lost broadcast already did the work.
    async fn already_done(&self, job: &Job) -> Result<bool, Fail> {
        let (to, data) = match job {
            Job::Attest { id, .. } => (self.cfg.attestations, factOfCall { uid: *id }.abi_encode()),
            Job::AddMember { id, .. } => (self.cfg.members.unwrap_or_default(), isRegisteredCall { memberKey: *id }.abi_encode()),
            // Its own lost broadcast, or another proof by the same person: counted once either way.
            Job::Endorse { topic, nullifier, .. } => (self.cfg.members.unwrap_or_default(), isUsedCall { topic: *topic, nullifier: *nullifier }.abi_encode()),
        };
        let out = self.p.call(TransactionRequest::default().to(to).input(data.into())).await.map_err(later)?;
        Ok(out.iter().any(|b| *b != 0))
    }

    async fn send(&self, j: &Pending, now: i64) -> Result<Option<TxHash>, Fail> {
        let chain = self.p.get_chain_id().await.map_err(later)?;
        if chain != self.cfg.chain_id { return Err(Fail::Later(format!("RPC is on chain {chain}"))); }
        let (to, data) = self.call(&j.job)?;
        if self.already_done(&j.job).await? { return Ok(None); }
        let tx = TransactionRequest::default().from(self.from).to(to).input(data.into());
        let gas = match self.p.estimate_gas(tx.clone()).await {
            Ok(g) => g + g / 5,
            // An execution revert comes back as an RPC error response; anything else is transport.
            Err(e) => return Err(match e.as_error_resp() { Some(r) if r.message.contains("revert") => Fail::Final(r.message.chars().take(160).collect()), _ => later(e) }),
        };
        if gas > self.cfg.max_gas { return Err(Fail::Final(format!("gas {gas} over limit"))); }
        let Eip1559Estimation { max_fee_per_gas, max_priority_fee_per_gas } = self.p.estimate_eip1559_fees().await.map_err(later)?;
        if max_fee_per_gas > self.cfg.max_fee_wei { return Err(Fail::Later("fee over limit".into())); }
        let (day, cost) = (now / 86400, u128::from(gas) * max_fee_per_gas);
        if self.store.spent(day).map_err(db)?.saturating_add(cost) > self.cfg.daily_budget_wei { return Err(Fail::Later("daily gas budget reached".into())); }
        let nonce = self.p.get_transaction_count(self.from).await.map_err(later)?;
        let tx = tx.with_nonce(nonce).with_chain_id(chain).with_gas_limit(gas).with_max_fee_per_gas(max_fee_per_gas).with_max_priority_fee_per_gas(max_priority_fee_per_gas);
        self.store.reserve(day, cost).map_err(db)?;
        let sent = self.p.send_transaction(tx).await.map_err(later)?;
        Ok(Some(*sent.tx_hash()))
    }

    pub async fn step(&self, now: i64) -> Result<Step, rusqlite::Error> {
        let Some(j) = self.store.next(now)? else { return Ok(Step::Idle) };
        if let ("SENT", Some(hash)) = (j.status.as_str(), j.tx_hash.as_deref().and_then(|h| h.parse::<TxHash>().ok())) {
            match self.p.get_transaction_receipt(hash).await {
                Ok(Some(r)) if r.status() => { self.store.confirmed(&j.id, r.block_number, now)?; tracing::info!(job = j.id, "confirmed"); }
                Ok(Some(_)) => self.store.failed(&j.id, "reverted", now)?,
                // Dropped from the mempool: resend. Contract-level uids make that safe.
                Ok(None) if now - j.updated_at > 120 => self.store.retry(&j.id, "not mined", j.attempts, now)?,
                Ok(None) | Err(_) => return Ok(Step::Wait),
            }
            return Ok(Step::Progress);
        }
        match self.send(&j, now).await {
            Ok(Some(h)) => { self.store.sent(&j.id, &h.to_string(), now)?; tracing::info!(job = j.id, tx = %h, "sent"); Ok(Step::Wait) }
            Ok(None) => { self.store.confirmed(&j.id, None, now)?; Ok(Step::Progress) }
            Err(Fail::Final(e)) => { tracing::warn!(job = j.id, e, "failed"); self.store.failed(&j.id, &e, now)?; Ok(Step::Progress) }
            Err(Fail::Later(e)) => { tracing::warn!(job = j.id, e, "will retry"); self.store.retry(&j.id, &e, j.attempts, now)?; Ok(Step::Wait) }
        }
    }

    pub async fn run(self) {
        loop {
            let pause = match self.step(crate::now()).await { Ok(Step::Progress) => 0, Ok(_) => 2, Err(e) => { tracing::error!(%e, "store"); 5 } };
            tokio::time::sleep(Duration::from_secs(pause)).await;
        }
    }
}
/// RPC errors can embed the endpoint URL and its API key, so only the kind is kept.
fn later<E: std::fmt::Display>(e: E) -> Fail {
    let s = e.to_string();
    Fail::Later(if s.contains("insufficient funds") { "insufficient funds".into() } else if s.contains("nonce") { "nonce conflict".into() } else { "rpc error".into() })
}
fn db(e: rusqlite::Error) -> Fail { Fail::Later(e.to_string()) }
