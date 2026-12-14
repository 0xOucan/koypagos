-- X-Wing public key (ML-KEM-768 + X25519), hex, and the auth_key signature over it and enc_key.
-- Empty for accounts whose app is older than the hybrid envelope.
ALTER TABLE accounts ADD COLUMN hybrid_key TEXT, ADD COLUMN hybrid_key_sig TEXT;
