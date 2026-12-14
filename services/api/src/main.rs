use koy_api::{config::Config, router, worker, App};
use std::{net::SocketAddr, time::Duration};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `koy-api openapi` prints the spec for SDK generation, without a database.
    let spec_only = std::env::args().nth(1).as_deref() == Some("openapi");
    if !spec_only {
        tracing_subscriber::fmt().json().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())).init();
    }
    let cfg = Config::from_env()?;
    let pool = sqlx::postgres::PgPoolOptions::new().max_connections(15).acquire_timeout(Duration::from_secs(5));
    if spec_only {
        let (_, api) = router(App::new(pool.connect_lazy(&cfg.database_url)?, cfg));
        println!("{}", api.to_pretty_json()?);
        return Ok(());
    }
    let db = pool.connect(&cfg.database_url).await?;
    sqlx::migrate!().run(&db).await?;
    let app = App::new(db, cfg.clone());
    tokio::spawn(worker(app.clone()));
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!(bind = cfg.bind, mode = cfg.provider.mode(), "KOY API ready");
    axum::serve(listener, router(app).0.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async { let _ = tokio::signal::ctrl_c().await; })
        .await?;
    Ok(())
}
