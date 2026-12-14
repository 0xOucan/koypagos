//! Durable job queue. State survives restarts; a job id is accepted once.
use crate::Job;
use rusqlite::{params, Connection, OptionalExtension, Result};
use serde::Serialize;
use std::{collections::BTreeMap, sync::{Mutex, MutexGuard}};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status { pub id: String, /// QUEUED, SENT, CONFIRMED or FAILED
    pub status: String, pub tx_hash: Option<String>, pub error: Option<String>, pub attempts: i64, /// One transaction is in flight at a time, so blocks order confirmations
    pub block: Option<i64> }
pub struct Pending { pub id: String, pub job: Job, pub status: String, pub tx_hash: Option<String>, pub attempts: i64, pub updated_at: i64 }

pub struct Store(Mutex<Connection>);

impl Store {
    pub fn open(path: &str) -> Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;
             CREATE TABLE IF NOT EXISTS jobs (id TEXT PRIMARY KEY, body TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'QUEUED', tx_hash TEXT, error TEXT, block INTEGER,
               attempts INTEGER NOT NULL DEFAULT 0, next_at INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
             CREATE INDEX IF NOT EXISTS jobs_due ON jobs (next_at) WHERE status IN ('QUEUED','SENT');
             CREATE TABLE IF NOT EXISTS spend (day INTEGER PRIMARY KEY, wei TEXT NOT NULL);",
        )?;
        Ok(Self(Mutex::new(db)))
    }
    fn db(&self) -> MutexGuard<'_, Connection> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }

    /// `None` when the id exists with different contents.
    pub fn enqueue(&self, job: &Job, now: i64) -> Result<Option<Status>> {
        let (id, body) = (job.id(), serde_json::to_string(job).expect("job serializes"));
        let same: bool = {
            let db = self.db();
            db.execute("INSERT INTO jobs (id,body,created_at,updated_at) VALUES (?1,?2,?3,?3) ON CONFLICT DO NOTHING", params![id, body, now])?;
            db.query_row("SELECT body=?2 FROM jobs WHERE id=?1", params![id, body], |r| r.get(0))?
        };
        if same { self.get(&id) } else { Ok(None) }
    }
    pub fn get(&self, id: &str) -> Result<Option<Status>> {
        self.db().query_row("SELECT id,status,tx_hash,error,attempts,block FROM jobs WHERE id=?1", [id], |r| Ok(Status { id: r.get(0)?, status: r.get(1)?, tx_hash: r.get(2)?, error: r.get(3)?, attempts: r.get(4)?, block: r.get(5)? })).optional()
    }
    /// Sent jobs first: the nonce must settle before anything new goes out.
    pub fn next(&self, now: i64) -> Result<Option<Pending>> {
        self.db().query_row(
            "SELECT id,body,status,tx_hash,attempts,updated_at FROM jobs WHERE status='SENT' OR (status='QUEUED' AND next_at<=?1) ORDER BY status='SENT' DESC, created_at, rowid LIMIT 1", [now],
            |r| { let body: String = r.get(1)?; Ok(Pending { id: r.get(0)?, job: serde_json::from_str(&body).map_err(|e| rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e)))?, status: r.get(2)?, tx_hash: r.get(3)?, attempts: r.get(4)?, updated_at: r.get(5)? }) },
        ).optional()
    }
    pub fn sent(&self, id: &str, tx: &str, now: i64) -> Result<()> { self.set(id, "SENT", Some(tx), None, 0, now) }
    pub fn confirmed(&self, id: &str, block: Option<u64>, now: i64) -> Result<()> {
        self.db().execute("UPDATE jobs SET block=?2 WHERE id=?1", params![id, block.map(|b| b as i64)])?;
        self.set(id, "CONFIRMED", None, None, 0, now)
    }
    pub fn failed(&self, id: &str, error: &str, now: i64) -> Result<()> { self.set(id, "FAILED", None, Some(error), 0, now) }
    pub fn retry(&self, id: &str, error: &str, attempts: i64, now: i64) -> Result<()> { self.set(id, "QUEUED", None, Some(error), now + (5 << attempts.clamp(0, 7)), now) }
    fn set(&self, id: &str, status: &str, tx: Option<&str>, error: Option<&str>, next: i64, now: i64) -> Result<()> {
        self.db().execute("UPDATE jobs SET status=?2, tx_hash=COALESCE(?3,tx_hash), error=?4, next_at=?5, updated_at=?6, attempts=attempts+(?2='QUEUED') WHERE id=?1", params![id, status, tx, error, next, now])?;
        Ok(())
    }
    pub fn counts(&self) -> Result<BTreeMap<String, i64>> {
        self.db().prepare("SELECT status, COUNT(*) FROM jobs GROUP BY status")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }
    pub fn spent(&self, day: i64) -> Result<u128> {
        Ok(self.db().query_row("SELECT wei FROM spend WHERE day=?1", [day], |r| r.get::<_, String>(0)).optional()?.and_then(|s| s.parse().ok()).unwrap_or(0))
    }
    /// Reserves the worst-case cost before broadcasting.
    pub fn reserve(&self, day: i64, wei: u128) -> Result<()> {
        let total = self.spent(day)?.saturating_add(wei).to_string();
        self.db().execute("INSERT INTO spend VALUES (?1,?2) ON CONFLICT(day) DO UPDATE SET wei=?2", params![day, total])?;
        Ok(())
    }
}
