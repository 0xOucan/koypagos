-- Timestamps are Unix seconds (UTC). Money is integer centavos.
CREATE TABLE accounts (
  id TEXT PRIMARY KEY,                 -- public pseudonym derived from auth_key
  auth_key TEXT NOT NULL UNIQUE,       -- Ed25519, hex
  enc_key TEXT NOT NULL,               -- X25519, hex
  enc_key_sig TEXT NOT NULL,           -- auth_key signature over enc_key
  activated_at BIGINT, suspended_at BIGINT, created_at BIGINT NOT NULL
);
CREATE TABLE challenges (challenge TEXT PRIMARY KEY, auth_key TEXT NOT NULL, expires_at BIGINT NOT NULL);
CREATE TABLE sessions (
  token_hash TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE, expires_at BIGINT NOT NULL
);
CREATE TABLE developer_keys (
  id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE, name TEXT NOT NULL,
  key_hash TEXT NOT NULL UNIQUE, scopes TEXT[] NOT NULL, calls BIGINT NOT NULL DEFAULT 0,
  created_at BIGINT NOT NULL, last_used_at BIGINT, revoked_at BIGINT
);
-- One bank account can activate one KOY account. Only a keyed hash is kept.
CREATE TABLE enrollment_nullifiers (nullifier TEXT PRIMARY KEY, account_id TEXT NOT NULL);

CREATE TABLE merchants (
  id TEXT PRIMARY KEY, account_id TEXT NOT NULL UNIQUE REFERENCES accounts(id), name TEXT NOT NULL,
  mode TEXT NOT NULL, uses_operator_account BOOLEAN NOT NULL DEFAULT FALSE,
  recipient_id TEXT UNIQUE, recipient_status TEXT NOT NULL, recipient_error TEXT, clabe_last4 TEXT,
  terms_accepted_at BIGINT NOT NULL, next_check_at BIGINT, created_at BIGINT NOT NULL
);

CREATE TABLE payments (
  id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts(id), merchant_id TEXT REFERENCES merchants(id),
  purpose TEXT NOT NULL CHECK (purpose IN ('SALE','REVEAL','ENROLLMENT')),
  amount_centavos BIGINT NOT NULL CHECK (amount_centavos > 0), concept TEXT NOT NULL, reference TEXT,
  num_ref TEXT NOT NULL, mode TEXT NOT NULL, provider_charge_id TEXT, qr_string TEXT, recipient_id TEXT,
  status TEXT NOT NULL CHECK (status IN ('CREATED','PENDING','PAID','EXPIRED','FAILED','RECONCILIATION_REQUIRED')),
  reason TEXT, late BOOLEAN NOT NULL DEFAULT FALSE, extra_payments INT NOT NULL DEFAULT 0,
  transaction_id TEXT, paid_at BIGINT, checkout_token TEXT NOT NULL UNIQUE, idempotency_key TEXT NOT NULL,
  expires_at BIGINT NOT NULL, created_at BIGINT NOT NULL, checks INT NOT NULL DEFAULT 0, next_check_at BIGINT,
  UNIQUE (account_id, idempotency_key), UNIQUE (mode, provider_charge_id), UNIQUE (mode, transaction_id)
);
CREATE INDEX payments_due ON payments (next_check_at) WHERE next_check_at IS NOT NULL;
CREATE TABLE payment_events (
  id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY, payment_id TEXT REFERENCES payments(id), mode TEXT NOT NULL,
  kind TEXT NOT NULL, source TEXT NOT NULL, transaction_id TEXT, amount_centavos BIGINT, detail TEXT, created_at BIGINT NOT NULL,
  UNIQUE (mode, transaction_id)
);
CREATE INDEX payment_events_payment ON payment_events (payment_id);

CREATE TABLE listings (
  id TEXT PRIMARY KEY, account_id TEXT NOT NULL REFERENCES accounts(id), kind TEXT NOT NULL CHECK (kind IN ('GOODS','SERVICES')),
  title TEXT NOT NULL, description TEXT NOT NULL, category TEXT NOT NULL, condition TEXT, price_centavos BIGINT NOT NULL,
  area TEXT NOT NULL, contact_price_centavos BIGINT NOT NULL DEFAULT 0 CHECK (contact_price_centavos >= 0),
  status TEXT NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE','PAUSED','CLOSED','REMOVED')),
  photo BYTEA, created_at BIGINT NOT NULL
);
CREATE INDEX listings_browse ON listings (created_at DESC) WHERE status='ACTIVE';
CREATE TABLE offers (
  id TEXT PRIMARY KEY, listing_id TEXT NOT NULL REFERENCES listings(id), seller_id TEXT NOT NULL REFERENCES accounts(id),
  buyer_id TEXT NOT NULL REFERENCES accounts(id), amount_centavos BIGINT NOT NULL CHECK (amount_centavos > 0), message TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('OPEN','ACCEPTED','REJECTED','WITHDRAWN','COMPLETED')),
  meeting_point_id TEXT, buyer_done BOOLEAN NOT NULL DEFAULT FALSE, seller_done BOOLEAN NOT NULL DEFAULT FALSE, created_at BIGINT NOT NULL
);
CREATE TABLE reveals (
  id TEXT PRIMARY KEY, listing_id TEXT NOT NULL REFERENCES listings(id), seller_id TEXT NOT NULL REFERENCES accounts(id),
  buyer_id TEXT NOT NULL REFERENCES accounts(id), payment_id TEXT UNIQUE REFERENCES payments(id), amount_centavos BIGINT NOT NULL,
  scope TEXT NOT NULL CHECK (scope IN ('PHONE','BUSINESS_ADDRESS')),
  status TEXT NOT NULL CHECK (status IN ('REQUESTED','PAYMENT_PENDING','PAYMENT_VERIFIED','DATA_DELIVERED','REFUND_REQUESTED','REFUND_VERIFIED','DISPUTED','RESOLVED','CANCELLED')),
  envelope JSONB, deadline_at BIGINT, missed_deadline BOOLEAN NOT NULL DEFAULT FALSE, created_at BIGINT NOT NULL
);
CREATE TABLE reviews (
  id TEXT PRIMARY KEY, event_id TEXT NOT NULL, event_kind TEXT NOT NULL CHECK (event_kind IN ('OFFER','REVEAL')),
  author_id TEXT NOT NULL REFERENCES accounts(id), subject_id TEXT NOT NULL REFERENCES accounts(id),
  rating INT NOT NULL CHECK (rating BETWEEN 1 AND 5), comment TEXT NOT NULL, created_at BIGINT NOT NULL,
  UNIQUE (event_id, author_id)
);
CREATE TABLE abuse_reports (
  id TEXT PRIMARY KEY, listing_id TEXT NOT NULL REFERENCES listings(id), reporter_id TEXT NOT NULL REFERENCES accounts(id),
  reason TEXT NOT NULL, created_at BIGINT NOT NULL, UNIQUE (listing_id, reporter_id)
);
-- Transactional outbox: written with the business change, delivered to the relayer later.
CREATE TABLE reputation_events (
  uid TEXT PRIMARY KEY, subject_id TEXT NOT NULL REFERENCES accounts(id), kind TEXT NOT NULL, mode TEXT NOT NULL,
  created_at BIGINT NOT NULL, relay_status TEXT NOT NULL DEFAULT 'QUEUED', tx_hash TEXT, attempts INT NOT NULL DEFAULT 0, next_try_at BIGINT NOT NULL DEFAULT 0
);
CREATE INDEX reputation_subject ON reputation_events (subject_id);
