mod error;
mod model;
mod routes;
mod session;
mod spin_gif;
mod state;

use std::{sync::Arc, time::Duration};

use crate::state::AppState;
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "random_events=info".into()),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL").map_err(
        |_| "DATABASE_URL must be set, e.g. postgres://user:pass@localhost/random_events",
    )?;
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".into());
    // Set COOKIE_SECURE=true when the app is served over https.
    let secure_cookies = std::env::var("COOKIE_SECURE").is_ok_and(|v| v == "true" || v == "1");

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    // Drop expired sessions once an hour.
    let cleanup_pool = pool.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(3600));
        loop {
            tick.tick().await;
            if let Err(e) = sqlx::query("DELETE FROM sessions WHERE expires_at < now()")
                .execute(&cleanup_pool)
                .await
            {
                tracing::warn!(error = %e, "session cleanup failed");
            }
        }
    });

    let state = AppState {
        pool,
        secure_cookies,
        gif_cache: Arc::default(),
        gif_slots: Arc::new(tokio::sync::Semaphore::new(2)),
    };

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("listening on http://{bind_addr}");
    axum::serve(listener, routes::router(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
