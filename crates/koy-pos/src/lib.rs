//! Local-first point of sale backed by SQLite. Every write that touches money or
//! stock is one transaction, and completing a sale is idempotent.
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum PosError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
}
type Result<T> = std::result::Result<T, PosError>;

/// Quantities are thousandths of the unit: 1 piece = 1000, 250 g = 250.
pub const MILLI: i64 = 1000;

/// Half-up rounding to the centavo, in integer arithmetic.
pub fn line_total(unit_price_centavos: i64, quantity_milli: i64) -> Option<i64> {
    let v = i128::from(unit_price_centavos) * i128::from(quantity_milli);
    i64::try_from((v + 500).div_euclid(1000)).ok()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub id: String,
    pub name: String,
    pub barcode: Option<String>,
    pub price_centavos: i64,
    pub unit: String,
    pub stock_milli: i64,
    pub favorite: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaleItem {
    pub product_id: Option<String>,
    pub name: String,
    pub unit_price_centavos: i64,
    pub quantity_milli: i64,
    #[serde(default)]
    pub line_centavos: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSale {
    pub id: String,
    pub items: Vec<SaleItem>,
    pub method: String,
    pub cash_received_centavos: Option<i64>,
    #[serde(default)]
    pub demo: bool,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sale {
    pub id: String,
    pub created_at: i64,
    pub completed_at: Option<i64>,
    pub total_centavos: i64,
    pub method: String,
    pub status: String,
    pub cash_received_centavos: Option<i64>,
    pub payment_id: Option<String>,
    pub demo: bool,
    pub items: Vec<SaleItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashSession {
    pub id: String,
    pub opened_at: i64,
    pub closed_at: Option<i64>,
    pub opening_centavos: i64,
    pub counted_centavos: Option<i64>,
    pub expected_centavos: i64,
}

pub struct Pos {
    db: Connection,
}

fn product(r: &Row) -> rusqlite::Result<Product> {
    Ok(Product {
        id: r.get(0)?, name: r.get(1)?, barcode: r.get(2)?, price_centavos: r.get(3)?,
        unit: r.get(4)?, stock_milli: r.get(5)?, favorite: r.get(6)?,
    })
}
const PRODUCT: &str = "id, name, barcode, price_centavos, unit, stock_milli, favorite";

/// Marks the sale completed and moves stock. Returns false if it already was.
fn complete(tx: &Connection, sale_id: &str, now: i64) -> Result<bool> {
    let n = tx.execute(
        "UPDATE sales SET status='COMPLETED', completed_at=?2 WHERE id=?1 AND status<>'COMPLETED'",
        params![sale_id, now],
    )?;
    if n == 0 {
        return Ok(false);
    }
    tx.execute(
        "INSERT INTO stock_movements (product_id, delta_milli, reason, ref, created_at)
         SELECT product_id, -SUM(quantity_milli), 'sale', sale_id, ?2 FROM sale_items
         WHERE sale_id=?1 AND product_id IS NOT NULL GROUP BY product_id",
        params![sale_id, now],
    )?;
    tx.execute(
        "UPDATE products SET updated_at=?2, stock_milli = stock_milli +
           (SELECT delta_milli FROM stock_movements m WHERE m.reason='sale' AND m.ref=?1 AND m.product_id=products.id)
         WHERE id IN (SELECT product_id FROM sale_items WHERE sale_id=?1 AND product_id IS NOT NULL)",
        params![sale_id, now],
    )?;
    Ok(true)
}

impl Pos {
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }
    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }
    fn init(db: Connection) -> Result<Self> {
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON;")?;
        db.execute_batch(include_str!("schema.sql"))?;
        Ok(Self { db })
    }

    pub fn products(&self) -> Result<Vec<Product>> {
        let sql = format!("SELECT {PRODUCT} FROM products WHERE archived=0 ORDER BY favorite DESC, name COLLATE NOCASE");
        let rows = self.db.prepare(&sql)?.query_map([], product)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// Creates or edits a product. `stock_milli` is the counted stock; the
    /// difference is recorded as a movement so history always adds up.
    pub fn save_product(&mut self, p: &Product, now: i64) -> Result<()> {
        if p.name.trim().is_empty() {
            return Err(PosError::Invalid("El producto necesita un nombre"));
        }
        if p.price_centavos < 0 {
            return Err(PosError::Invalid("El precio no puede ser negativo"));
        }
        let code = p.barcode.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(code) = code {
            // An archived product must not keep its barcode hostage.
            tx.execute("UPDATE products SET barcode=NULL WHERE barcode=?1 AND archived=1 AND id<>?2", params![code, p.id])?;
            let taken: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM products WHERE barcode=?1 AND id<>?2)", params![code, p.id], |r| r.get(0))?;
            if taken {
                return Err(PosError::Invalid("Ya hay un producto con ese código de barras"));
            }
        }
        let before: i64 = tx
            .query_row("SELECT stock_milli FROM products WHERE id=?1", [&p.id], |r| r.get(0))
            .optional()?
            .unwrap_or(0);
        tx.execute(
            "INSERT INTO products (id,name,barcode,price_centavos,unit,stock_milli,favorite,updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(id) DO UPDATE SET name=?2, barcode=?3, price_centavos=?4, unit=?5, stock_milli=?6, favorite=?7, updated_at=?8, archived=0",
            params![p.id, p.name.trim(), code, p.price_centavos, p.unit, p.stock_milli, p.favorite, now],
        )?;
        if p.stock_milli != before {
            tx.execute(
                "INSERT INTO stock_movements (product_id,delta_milli,reason,ref,created_at)
                 VALUES (?1,?2,'adjust',(SELECT COALESCE(MAX(id),0)+1 FROM stock_movements),?3)",
                params![p.id, p.stock_milli - before, now],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn archive_product(&mut self, id: &str) -> Result<()> {
        self.db.execute("UPDATE products SET archived=1 WHERE id=?1", [id])?;
        Ok(())
    }

    /// Persists a sale. Cash completes at once; CoDi stays PENDING until
    /// `complete_codi`. Re-sending the same id returns the stored sale.
    pub fn create_sale(&mut self, s: &NewSale) -> Result<Sale> {
        if let Some(existing) = self.sale(&s.id)? {
            return Ok(existing);
        }
        if s.items.is_empty() {
            return Err(PosError::Invalid("La venta está vacía"));
        }
        let mut total = 0i64;
        let mut lines = Vec::with_capacity(s.items.len());
        for i in &s.items {
            if i.quantity_milli <= 0 || i.unit_price_centavos < 0 {
                return Err(PosError::Invalid("Cantidad o precio inválido"));
            }
            let line = line_total(i.unit_price_centavos, i.quantity_milli).ok_or(PosError::Invalid("Monto demasiado grande"))?;
            total = total.checked_add(line).ok_or(PosError::Invalid("Monto demasiado grande"))?;
            lines.push(line);
        }
        if total <= 0 {
            return Err(PosError::Invalid("El total debe ser mayor a cero"));
        }
        let cash = match s.method.as_str() {
            "cash" => {
                let got = s.cash_received_centavos.unwrap_or(total);
                if got < total {
                    return Err(PosError::Invalid("El efectivo recibido no alcanza"));
                }
                Some(got)
            }
            "codi" => None,
            _ => return Err(PosError::Invalid("Forma de pago desconocida")),
        };
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute(
            "INSERT INTO sales (id,created_at,total_centavos,method,status,cash_received_centavos,demo) VALUES (?1,?2,?3,?4,'PENDING',?5,?6)",
            params![s.id, s.now, total, s.method, cash, s.demo],
        )?;
        for (n, (i, line)) in s.items.iter().zip(&lines).enumerate() {
            tx.execute(
                "INSERT INTO sale_items (sale_id,line,product_id,name,unit_price_centavos,quantity_milli,line_centavos) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![s.id, n as i64, i.product_id, i.name, i.unit_price_centavos, i.quantity_milli, line],
            )?;
        }
        if s.method == "cash" {
            complete(&tx, &s.id, s.now)?;
        }
        tx.commit()?;
        self.sale(&s.id)?.ok_or(PosError::Invalid("La venta no se guardó"))
    }

    pub fn attach_payment(&mut self, sale_id: &str, payment_id: &str, demo: bool) -> Result<()> {
        let n = self.db.execute(
            "UPDATE sales SET payment_id=?2, demo=?3 WHERE id=?1 AND method='codi' AND status='PENDING'",
            params![sale_id, payment_id, demo],
        )?;
        if n == 0 { Err(PosError::Invalid("La venta ya no está pendiente")) } else { Ok(()) }
    }

    /// Called once the KOY API reports the payment as PAID. Idempotent. Accepts a
    /// CANCELLED sale too: a late settlement means the money did arrive.
    pub fn complete_codi(&mut self, payment_id: &str, now: i64) -> Result<bool> {
        let tx = self.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id: Option<String> = tx
            .query_row("SELECT id FROM sales WHERE payment_id=?1 AND method='codi'", [payment_id], |r| r.get(0))
            .optional()?;
        let id = id.ok_or(PosError::Invalid("No hay venta para ese pago"))?;
        let changed = complete(&tx, &id, now)?;
        tx.commit()?;
        Ok(changed)
    }

    pub fn cancel_sale(&mut self, sale_id: &str) -> Result<()> {
        self.db.execute("UPDATE sales SET status='CANCELLED' WHERE id=?1 AND status='PENDING'", [sale_id])?;
        Ok(())
    }

    pub fn sale(&self, id: &str) -> Result<Option<Sale>> {
        Ok(self.query_sales("WHERE id=?1", params![id])?.pop())
    }
    pub fn sales(&self, from: i64, to: i64) -> Result<Vec<Sale>> {
        self.query_sales("WHERE created_at>=?1 AND created_at<?2", params![from, to])
    }
    /// CoDi sales to re-check after a restart, including cancelled ones that could
    /// still settle late. One without a payment id was interrupted before its QR
    /// was shown, so nobody can have paid it.
    pub fn unsettled(&self, since: i64) -> Result<Vec<Sale>> {
        self.query_sales("WHERE method='codi' AND (payment_id IS NOT NULL OR status='PENDING') AND status<>'COMPLETED' AND created_at>=?1", params![since])
    }

    fn query_sales(&self, filter: &str, args: &[&dyn rusqlite::ToSql]) -> Result<Vec<Sale>> {
        let sql = format!(
            "SELECT id,created_at,completed_at,total_centavos,method,status,cash_received_centavos,payment_id,demo FROM sales {filter} ORDER BY created_at DESC"
        );
        let mut sales: Vec<Sale> = self
            .db
            .prepare(&sql)?
            .query_map(args, |r| {
                Ok(Sale {
                    id: r.get(0)?, created_at: r.get(1)?, completed_at: r.get(2)?, total_centavos: r.get(3)?, method: r.get(4)?,
                    status: r.get(5)?, cash_received_centavos: r.get(6)?, payment_id: r.get(7)?, demo: r.get(8)?, items: vec![],
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut items = self.db.prepare("SELECT product_id,name,unit_price_centavos,quantity_milli,line_centavos FROM sale_items WHERE sale_id=?1 ORDER BY line")?;
        for s in &mut sales {
            s.items = items
                .query_map([&s.id], |r| {
                    Ok(SaleItem { product_id: r.get(0)?, name: r.get(1)?, unit_price_centavos: r.get(2)?, quantity_milli: r.get(3)?, line_centavos: r.get(4)? })
                })?
                .collect::<rusqlite::Result<_>>()?;
        }
        Ok(sales)
    }

    pub fn open_session(&mut self, id: &str, opening: i64, now: i64) -> Result<CashSession> {
        if opening < 0 {
            return Err(PosError::Invalid("El fondo no puede ser negativo"));
        }
        if self.current_session()?.is_some() {
            return Err(PosError::Invalid("La caja ya está abierta"));
        }
        self.db.execute("INSERT INTO cash_sessions (id,opened_at,opening_centavos) VALUES (?1,?2,?3)", params![id, now, opening])?;
        self.current_session()?.ok_or(PosError::Invalid("No se abrió la caja"))
    }

    pub fn current_session(&self) -> Result<Option<CashSession>> {
        Ok(self
            .db
            .query_row(
                "SELECT id, opened_at, opening_centavos, opening_centavos + COALESCE((SELECT SUM(total_centavos) FROM sales
                   WHERE method='cash' AND status='COMPLETED' AND completed_at>=cash_sessions.opened_at),0)
                 FROM cash_sessions WHERE closed_at IS NULL",
                [],
                |r| Ok(CashSession { id: r.get(0)?, opened_at: r.get(1)?, closed_at: None, opening_centavos: r.get(2)?, counted_centavos: None, expected_centavos: r.get(3)? }),
            )
            .optional()?)
    }

    pub fn close_session(&mut self, counted: i64, now: i64) -> Result<CashSession> {
        let mut s = self.current_session()?.ok_or(PosError::Invalid("La caja está cerrada"))?;
        self.db.execute(
            "UPDATE cash_sessions SET closed_at=?2, counted_centavos=?3, expected_centavos=?4 WHERE id=?1",
            params![s.id, now, counted, s.expected_centavos],
        )?;
        s.closed_at = Some(now);
        s.counted_centavos = Some(counted);
        Ok(s)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.db.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional()?)
    }
    pub fn set_setting(&mut self, key: &str, value: &str) -> Result<()> {
        self.db.execute("INSERT INTO settings VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", params![key, value])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos() -> Pos {
        let mut p = Pos::in_memory().unwrap();
        p.save_product(&coke(), 1).unwrap();
        p
    }
    fn coke() -> Product {
        Product { id: "p1".into(), name: "Refresco".into(), barcode: Some("7501055300075".into()), price_centavos: 1850, unit: "pza".into(), stock_milli: 10 * MILLI, favorite: false }
    }
    fn sale(id: &str, method: &str, qty: i64) -> NewSale {
        let item = SaleItem { product_id: Some("p1".into()), name: "Refresco".into(), unit_price_centavos: 1850, quantity_milli: qty, line_centavos: 0 };
        NewSale { id: id.into(), items: vec![item], method: method.into(), cash_received_centavos: None, demo: false, now: 100 }
    }
    fn stock(p: &Pos) -> i64 {
        p.products().unwrap()[0].stock_milli
    }

    #[test]
    fn fractional_lines_round_half_up() {
        assert_eq!(line_total(1999, 250), Some(500)); // 499.75
        assert_eq!(line_total(1, 500), Some(1));
        assert_eq!(line_total(1, 499), Some(0));
        assert_eq!(line_total(i64::MAX, 2000), None);
    }

    #[test]
    fn cash_sale_completes_once_even_if_resent() {
        let mut p = pos();
        let s = sale("s1", "cash", 2 * MILLI);
        assert_eq!(p.create_sale(&s).unwrap().status, "COMPLETED");
        p.create_sale(&s).unwrap();
        assert_eq!(stock(&p), 8 * MILLI);
        assert_eq!(p.sales(0, 1000).unwrap().len(), 1);
    }

    #[test]
    fn codi_moves_stock_exactly_once_and_only_when_paid() {
        let mut p = pos();
        p.create_sale(&sale("s1", "codi", MILLI)).unwrap();
        p.attach_payment("s1", "pay_1", false).unwrap();
        assert_eq!(stock(&p), 10 * MILLI);
        assert_eq!(p.unsettled(0).unwrap().len(), 1);
        assert!(p.complete_codi("pay_1", 200).unwrap());
        assert!(!p.complete_codi("pay_1", 201).unwrap());
        assert_eq!(stock(&p), 9 * MILLI);
        assert!(p.unsettled(0).unwrap().is_empty());
    }

    #[test]
    fn late_payment_revives_a_cancelled_sale() {
        let mut p = pos();
        p.create_sale(&sale("s1", "codi", MILLI)).unwrap();
        p.attach_payment("s1", "pay_1", false).unwrap();
        p.cancel_sale("s1").unwrap();
        assert!(p.complete_codi("pay_1", 200).unwrap());
        assert_eq!(p.sale("s1").unwrap().unwrap().status, "COMPLETED");
    }

    #[test]
    fn same_product_on_two_lines_decrements_the_sum() {
        let mut p = pos();
        let mut s = sale("s1", "cash", MILLI);
        s.items.push(s.items[0].clone());
        p.create_sale(&s).unwrap();
        assert_eq!(stock(&p), 8 * MILLI);
    }

    #[test]
    fn survives_restart_with_a_pending_payment() {
        let dir = std::env::temp_dir().join(format!("koy-pos-{}", std::process::id()));
        let _ = std::fs::remove_file(&dir);
        {
            let mut p = Pos::open(&dir).unwrap();
            p.save_product(&coke(), 1).unwrap();
            p.create_sale(&sale("s1", "codi", MILLI)).unwrap();
            p.attach_payment("s1", "pay_1", false).unwrap();
        }
        let mut p = Pos::open(&dir).unwrap();
        assert_eq!(p.unsettled(0).unwrap()[0].payment_id.as_deref(), Some("pay_1"));
        assert!(p.complete_codi("pay_1", 300).unwrap());
        std::fs::remove_file(&dir).unwrap();
    }

    #[test]
    fn history_of_movements_adds_up_to_stock() {
        let mut p = pos();
        p.create_sale(&sale("s1", "cash", 3 * MILLI)).unwrap();
        p.save_product(&Product { stock_milli: 20 * MILLI, ..coke() }, 2).unwrap();
        let sum: i64 = p.db.query_row("SELECT SUM(delta_milli) FROM stock_movements", [], |r| r.get(0)).unwrap();
        assert_eq!(sum, stock(&p));
    }

    #[test]
    fn cash_closing_counts_only_cash() {
        let mut p = pos();
        p.open_session("c1", 5000, 50).unwrap();
        assert!(p.open_session("c2", 0, 51).is_err());
        p.create_sale(&sale("s1", "cash", MILLI)).unwrap();
        p.create_sale(&sale("s2", "codi", MILLI)).unwrap();
        let closed = p.close_session(6800, 200).unwrap();
        assert_eq!((closed.expected_centavos, closed.counted_centavos), (6850, Some(6800)));
        assert!(p.current_session().unwrap().is_none());
    }

    #[test]
    fn rejects_bad_input() {
        let mut p = pos();
        assert!(p.create_sale(&NewSale { items: vec![], ..sale("x", "cash", 1) }).is_err());
        assert!(p.create_sale(&NewSale { cash_received_centavos: Some(1), ..sale("x", "cash", MILLI) }).is_err());
        assert!(p.create_sale(&sale("x", "cash", -5)).is_err());
        assert!(p.save_product(&Product { id: "p2".into(), ..coke() }, 3).is_err()); // duplicate barcode
        assert_eq!(stock(&p), 10 * MILLI);
    }

    #[test]
    fn archived_product_releases_its_barcode() {
        let mut p = pos();
        p.archive_product("p1").unwrap();
        p.save_product(&Product { id: "p2".into(), ..coke() }, 3).unwrap();
        assert_eq!(p.products().unwrap().len(), 1);
    }
}
