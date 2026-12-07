use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use axum::{body::Bytes, extract::FromRef};
use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    /// Adds `Secure` to the session cookie (set COOKIE_SECURE=true behind https).
    pub secure_cookies: bool,
    /// Rendered event GIFs, keyed by event id + winner.
    pub gif_cache: Arc<Mutex<HashMap<String, Bytes>>>,
    /// Limits how many GIFs render at once (it's CPU work on a public URL).
    pub gif_slots: Arc<tokio::sync::Semaphore>,
}

impl FromRef<AppState> for PgPool {
    fn from_ref(s: &AppState) -> PgPool {
        s.pool.clone()
    }
}

pub const GIF_CACHE_MAX: usize = 200;
