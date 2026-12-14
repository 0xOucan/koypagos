CREATE TABLE members (
  account_id TEXT PRIMARY KEY REFERENCES accounts(id), commitment TEXT NOT NULL UNIQUE, created_at BIGINT NOT NULL,
  relay_status TEXT NOT NULL DEFAULT 'QUEUED', tx_hash TEXT, block BIGINT, attempts INT NOT NULL DEFAULT 0, next_try_at BIGINT NOT NULL DEFAULT 0
);
-- No account column on purpose: the proof does not reveal who endorsed.
CREATE TABLE endorsements (
  nullifier TEXT PRIMARY KEY, point_id TEXT NOT NULL, job TEXT NOT NULL, created_at BIGINT NOT NULL,
  relay_status TEXT NOT NULL DEFAULT 'QUEUED', tx_hash TEXT, attempts INT NOT NULL DEFAULT 0, next_try_at BIGINT NOT NULL DEFAULT 0
);
