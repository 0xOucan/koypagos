//! Thin Tauri shell: exposes the SQLite POS to the web UI. No business rules here.
use koy_pos::{CashSession, NewSale, Pos, Product, Sale};
use std::sync::Mutex;
use tauri::{Manager, State};

type Db<'a> = State<'a, Mutex<Pos>>;
type R<T> = Result<T, String>;

fn with<T>(db: Db, f: impl FnOnce(&mut Pos) -> Result<T, koy_pos::PosError>) -> R<T> {
    let mut pos = db.lock().map_err(|_| "La base de datos no está disponible".to_string())?;
    f(&mut pos).map_err(|e| e.to_string())
}

#[tauri::command]
fn products(db: Db) -> R<Vec<Product>> { with(db, |p| p.products()) }
#[tauri::command]
fn save_product(db: Db, product: Product, now: i64) -> R<()> { with(db, |p| p.save_product(&product, now)) }
#[tauri::command]
fn archive_product(db: Db, id: String) -> R<()> { with(db, |p| p.archive_product(&id)) }
#[tauri::command]
fn create_sale(db: Db, sale: NewSale) -> R<Sale> { with(db, |p| p.create_sale(&sale)) }
#[tauri::command]
fn attach_payment(db: Db, sale_id: String, payment_id: String, demo: bool) -> R<()> { with(db, |p| p.attach_payment(&sale_id, &payment_id, demo)) }
#[tauri::command]
fn complete_codi(db: Db, payment_id: String, now: i64) -> R<bool> { with(db, |p| p.complete_codi(&payment_id, now)) }
#[tauri::command]
fn cancel_sale(db: Db, sale_id: String) -> R<()> { with(db, |p| p.cancel_sale(&sale_id)) }
#[tauri::command]
fn get_sale(db: Db, id: String) -> R<Option<Sale>> { with(db, |p| p.sale(&id)) }
#[tauri::command]
fn sales(db: Db, from: i64, to: i64) -> R<Vec<Sale>> { with(db, |p| p.sales(from, to)) }
#[tauri::command]
fn unsettled(db: Db, since: i64) -> R<Vec<Sale>> { with(db, |p| p.unsettled(since)) }
#[tauri::command]
fn open_session(db: Db, id: String, opening: i64, now: i64) -> R<CashSession> { with(db, |p| p.open_session(&id, opening, now)) }
#[tauri::command]
fn current_session(db: Db) -> R<Option<CashSession>> { with(db, |p| p.current_session()) }
#[tauri::command]
fn close_session(db: Db, counted: i64, now: i64) -> R<CashSession> { with(db, |p| p.close_session(counted, now)) }
#[tauri::command]
fn setting(db: Db, key: String) -> R<Option<String>> { with(db, |p| p.setting(&key)) }
#[tauri::command]
fn set_setting(db: Db, key: String, value: String) -> R<()> { with(db, |p| p.set_setting(&key, &value)) }

#[cfg(target_os = "android")]
mod secret {
    use tauri::{plugin::{Builder, PluginHandle, TauriPlugin}, AppHandle, Manager, Runtime};
    pub struct Secret<R: Runtime>(PluginHandle<R>);
    #[derive(serde::Deserialize)]
    struct Read { value: Option<String> }

    /// Registers the Kotlin Keystore bridge. It exposes nothing to the WebView.
    pub fn init<R: Runtime>() -> TauriPlugin<R> {
        Builder::new("secret").setup(|app, api| {
            app.manage(Secret(api.register_android_plugin("mx.koy.app", "SecretPlugin")?));
            Ok(())
        }).build()
    }
    #[tauri::command]
    pub async fn read_secret(app: AppHandle) -> Result<Option<String>, String> {
        app.state::<Secret<tauri::Wry>>().0.run_mobile_plugin::<Read>("read", ()).map(|r| r.value).map_err(|e| e.to_string())
    }
    #[tauri::command]
    pub async fn write_secret(app: AppHandle, value: String) -> Result<(), String> {
        app.state::<Secret<tauri::Wry>>().0.run_mobile_plugin::<serde_json::Value>("write", serde_json::json!({ "value": value })).map(|_| ()).map_err(|e| e.to_string())
    }
}
#[cfg(not(target_os = "android"))]
mod secret {
    const MSG: &str = "La cuenta segura solo está disponible en Android";
    #[tauri::command]
    pub async fn read_secret() -> Result<Option<String>, String> { Err(MSG.into()) }
    #[tauri::command]
    pub async fn write_secret(value: String) -> Result<(), String> { let _ = value; Err(MSG.into()) }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_barcode_scanner::init());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(secret::init());
    builder
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(Mutex::new(Pos::open(dir.join("koy.db"))?));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            products, save_product, archive_product, create_sale, attach_payment, complete_codi, cancel_sale,
            get_sale, sales, unsettled, open_session, current_session, close_session, setting, set_setting,
            secret::read_secret, secret::write_secret
        ])
        .run(tauri::generate_context!())
        .expect("error while running KOY");
}
