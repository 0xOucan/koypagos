CREATE TABLE IF NOT EXISTS products (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, barcode TEXT UNIQUE,
  price_centavos INTEGER NOT NULL CHECK (price_centavos >= 0),
  unit TEXT NOT NULL CHECK (unit IN ('pza','kg','l')),
  stock_milli INTEGER NOT NULL DEFAULT 0,
  favorite INTEGER NOT NULL DEFAULT 0, archived INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS cash_sessions (
  id TEXT PRIMARY KEY, opened_at INTEGER NOT NULL, closed_at INTEGER,
  opening_centavos INTEGER NOT NULL, counted_centavos INTEGER, expected_centavos INTEGER
);
CREATE UNIQUE INDEX IF NOT EXISTS one_open_session ON cash_sessions ((1)) WHERE closed_at IS NULL;
CREATE TABLE IF NOT EXISTS sales (
  id TEXT PRIMARY KEY, created_at INTEGER NOT NULL, completed_at INTEGER,
  total_centavos INTEGER NOT NULL CHECK (total_centavos > 0),
  method TEXT NOT NULL CHECK (method IN ('cash','codi')),
  status TEXT NOT NULL CHECK (status IN ('PENDING','COMPLETED','CANCELLED')),
  cash_received_centavos INTEGER, payment_id TEXT UNIQUE,
  demo INTEGER NOT NULL DEFAULT 0, note TEXT
);
CREATE TABLE IF NOT EXISTS sale_items (
  sale_id TEXT NOT NULL REFERENCES sales(id), line INTEGER NOT NULL, product_id TEXT, name TEXT NOT NULL,
  unit_price_centavos INTEGER NOT NULL, quantity_milli INTEGER NOT NULL CHECK (quantity_milli > 0),
  line_centavos INTEGER NOT NULL, PRIMARY KEY (sale_id, line)
);
-- One movement per (reason, reference, product): a sale can never decrement twice.
CREATE TABLE IF NOT EXISTS stock_movements (
  id INTEGER PRIMARY KEY AUTOINCREMENT, product_id TEXT NOT NULL REFERENCES products(id),
  delta_milli INTEGER NOT NULL, reason TEXT NOT NULL, ref TEXT NOT NULL, created_at INTEGER NOT NULL,
  UNIQUE (reason, ref, product_id)
);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
