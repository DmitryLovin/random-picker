//! Cookie sessions: 7 days, extended on use but at most once an hour.

use std::convert::Infallible;

use axum::{
    extract::{FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    state::AppState,
};

pub const COOKIE: &str = "sid";
pub const SESSION_DAYS: i32 = 7;

#[derive(Debug, Clone, Serialize)]
pub struct CurrentUser {
    pub id: Uuid,
    pub email: String,
}

/// Set by [`layer`] on every API request.
#[derive(Debug, Clone)]
pub struct MaybeUser(pub Option<CurrentUser>);

impl<S: Send + Sync> FromRequestParts<S> for MaybeUser {
    type Rejection = Infallible;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(parts
            .extensions
            .get::<MaybeUser>()
            .cloned()
            .unwrap_or(MaybeUser(None)))
    }
}

/// Use as a handler argument to require a signed-in user (401 otherwise).
impl<S: Send + Sync> FromRequestParts<S> for CurrentUser {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, AppError> {
        parts
            .extensions
            .get::<MaybeUser>()
            .and_then(|m| m.0.clone())
            .ok_or(AppError::Unauthorized)
    }
}

fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub fn session_cookie(token: &str, secure: bool) -> HeaderValue {
    let max_age = SESSION_DAYS * 24 * 60 * 60;
    let secure = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}"
    ))
    .expect("token is hex")
}

pub fn clear_cookie(secure: bool) -> HeaderValue {
    let secure = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{COOKIE}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{secure}"
    ))
    .expect("static")
}

pub fn read_cookie(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|s| s.split(';'))
        .find_map(|pair| {
            let (k, v) = pair.trim().split_once('=')?;
            (k == COOKIE && !v.is_empty()).then(|| v.to_owned())
        })
}

/// Creates a session and returns the token to put in the cookie.
pub async fn create(db: impl sqlx::PgExecutor<'_>, user_id: Uuid) -> AppResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| AppError::Internal(format!("rng: {e}")))?;
    let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at)
         VALUES ($1, $2, now() + make_interval(days => $3))",
    )
    .bind(hash_token(&token))
    .bind(user_id)
    .bind(SESSION_DAYS)
    .execute(db)
    .await?;
    Ok(token)
}

pub async fn delete(db: impl sqlx::PgExecutor<'_>, token: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
        .bind(hash_token(token))
        .execute(db)
        .await?;
    Ok(())
}

/// Finds the session; if it was last extended over an hour ago, extends it
/// to 7 days from now. Returns the user and whether it was extended.
async fn lookup(pool: &sqlx::PgPool, token: &str) -> AppResult<Option<(CurrentUser, bool)>> {
    let row: Option<(Uuid, String, bool)> = sqlx::query_as(
        "WITH s AS (
             SELECT token_hash, user_id, refreshed_at < now() - interval '1 hour' AS stale
             FROM sessions WHERE token_hash = $1 AND expires_at > now()
         ), extended AS (
             UPDATE sessions
             SET refreshed_at = now(), expires_at = now() + make_interval(days => $2)
             WHERE token_hash = (SELECT token_hash FROM s WHERE stale)
         )
         SELECT s.user_id, u.email, s.stale FROM s JOIN users u ON u.id = s.user_id",
    )
    .bind(hash_token(token))
    .bind(SESSION_DAYS)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(id, email, stale)| (CurrentUser { id, email }, stale)))
}

/// Middleware for the API: resolves the cookie to a user, extends the session
/// when due, and drops a cookie that no longer matches a session.
pub async fn layer(State(st): State<AppState>, mut req: Request, next: Next) -> Response {
    let mut user = None;
    let mut set_cookie = None;
    if let Some(token) = read_cookie(req.headers()) {
        match lookup(&st.pool, &token).await {
            Ok(Some((u, extended))) => {
                user = Some(u);
                if extended {
                    set_cookie = Some(session_cookie(&token, st.secure_cookies));
                }
            }
            Ok(None) => set_cookie = Some(clear_cookie(st.secure_cookies)),
            Err(e) => return e.into_response(),
        }
    }
    req.extensions_mut().insert(MaybeUser(user));
    let mut res = next.run(req).await;
    // A handler that sets its own cookie (login, logout) wins.
    if let Some(c) = set_cookie
        && !res.headers().contains_key(header::SET_COOKIE)
    {
        res.headers_mut().append(header::SET_COOKIE, c);
    }
    res
}
