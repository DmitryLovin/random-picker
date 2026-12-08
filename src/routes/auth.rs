//! Email + 6-digit PIN sign-up / sign-in, and session endpoints.
//!
//! A 6-digit PIN is only 1,000,000 combinations, so guessing is limited:
//! every 5th wrong PIN locks the account, for 15 minutes the first time and
//! twice as long each time after (capped at 24 hours). PINs are stored as
//! Argon2id hashes.

use std::sync::LazyLock;

use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult, is_unique_violation},
    session::{self, CurrentUser},
    state::AppState,
};

const WRONG: &str = "wrong email or PIN";

#[derive(Deserialize)]
pub struct Credentials {
    email: String,
    pin: String,
}

fn clean_email(email: &str) -> AppResult<String> {
    let email = email.trim().to_owned();
    let valid = email.len() <= 254
        && !email.chars().any(char::is_whitespace)
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        });
    if !valid {
        return Err(AppError::bad("enter a valid email address"));
    }
    Ok(email)
}

/// Exactly 6 digits, and not trivially guessable (000000, 123456, 987654, ...).
fn check_new_pin(pin: &str) -> AppResult<()> {
    let digits: Vec<i8> = pin.bytes().map(|b| b.wrapping_sub(b'0') as i8).collect();
    if digits.len() != 6 || digits.iter().any(|d| !(0..=9).contains(d)) {
        return Err(AppError::bad("PIN must be exactly 6 digits"));
    }
    let steps: Vec<i8> = digits.windows(2).map(|w| w[1] - w[0]).collect();
    if steps.iter().all(|&s| s == 0)
        || steps.iter().all(|&s| s == 1)
        || steps.iter().all(|&s| s == -1)
    {
        return Err(AppError::bad("PIN is too easy to guess, pick another one"));
    }
    Ok(())
}

async fn hash_pin(pin: String) -> AppResult<String> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(pin.as_bytes())
            .map(|h| h.to_string())
            .map_err(|e| AppError::Internal(format!("hash: {e}")))
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

async fn pin_matches(pin: String, hash: String) -> AppResult<bool> {
    tokio::task::spawn_blocking(move || {
        let parsed = PasswordHash::new(&hash)
            .map_err(|e| AppError::Internal(format!("stored hash: {e}")))?;
        Ok(Argon2::default()
            .verify_password(pin.as_bytes(), &parsed)
            .is_ok())
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

/// Checked against when the email is unknown, so both cases take as long.
static DUMMY_HASH: LazyLock<String> = LazyLock::new(|| {
    Argon2::default()
        .hash_password(b"dummy-pin")
        .expect("hash")
        .to_string()
});

fn signed_in(st: &AppState, token: &str, user: CurrentUser) -> impl IntoResponse + use<> {
    (
        [(
            header::SET_COOKIE,
            session::session_cookie(token, st.secure_cookies),
        )],
        Json(user),
    )
}

pub async fn register(
    State(st): State<AppState>,
    Json(body): Json<Credentials>,
) -> AppResult<impl IntoResponse> {
    let email = clean_email(&body.email)?;
    check_new_pin(&body.pin)?;
    let pin_hash = hash_pin(body.pin).await?;

    let mut tx = st.pool.begin().await?;
    let user_id: Uuid =
        sqlx::query_scalar("INSERT INTO users (email, pin_hash) VALUES ($1, $2) RETURNING id")
            .bind(&email)
            .bind(pin_hash)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| {
                if is_unique_violation(&e) {
                    AppError::Conflict("an account with this email already exists".into())
                } else {
                    e.into()
                }
            })?;
    // Templates and events from before accounts existed go to the very first user.
    for sql in [
        "UPDATE templates SET user_id = $1
         WHERE user_id IS NULL AND (SELECT count(*) FROM users) = 1",
        "UPDATE events SET user_id = $1
         WHERE user_id IS NULL AND (SELECT count(*) FROM users) = 1",
    ] {
        sqlx::query(sql).bind(user_id).execute(&mut *tx).await?;
    }
    let token = session::create(&mut *tx, user_id).await?;
    tx.commit().await?;

    tracing::info!(%user_id, %email, "user signed up");
    Ok(signed_in(&st, &token, CurrentUser { id: user_id, email }))
}

pub async fn login(
    State(st): State<AppState>,
    Json(body): Json<Credentials>,
) -> AppResult<impl IntoResponse> {
    let email = body.email.trim();

    // Count the attempt *before* checking the PIN, in one statement, and lock
    // on every 5th: parallel guesses can't get past the limit.
    let attempt: Option<(Uuid, String, String)> = sqlx::query_as(
        "UPDATE users SET
             failed_logins = failed_logins + 1,
             locked_until = CASE WHEN (failed_logins + 1) % 5 = 0
                 THEN now() + LEAST(interval '15 minutes' * power(2, (failed_logins + 1) / 5 - 1),
                                    interval '24 hours')
                 ELSE locked_until END
         WHERE lower(email) = lower($1) AND (locked_until IS NULL OR locked_until <= now())
         RETURNING id, email, pin_hash",
    )
    .bind(email)
    .fetch_optional(&st.pool)
    .await?;

    let Some((user_id, email, pin_hash)) = attempt else {
        let locked_minutes: Option<f64> = sqlx::query_scalar(
            "SELECT ceil(extract(epoch FROM locked_until - now()) / 60)::float8
             FROM users WHERE lower(email) = lower($1) AND locked_until > now()",
        )
        .bind(email)
        .fetch_optional(&st.pool)
        .await?;
        if let Some(m) = locked_minutes {
            return Err(AppError::TooManyRequests(format!(
                "too many wrong PINs, try again in {} min",
                m.max(1.0) as i64
            )));
        }
        pin_matches(body.pin, DUMMY_HASH.clone()).await?; // same timing as a real check
        return Err(AppError::bad(WRONG));
    };

    if !pin_matches(body.pin, pin_hash).await? {
        tracing::info!(%user_id, "wrong PIN");
        return Err(AppError::bad(WRONG));
    }

    let mut tx = st.pool.begin().await?;
    sqlx::query("UPDATE users SET failed_logins = 0, locked_until = NULL WHERE id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let token = session::create(&mut *tx, user_id).await?;
    tx.commit().await?;
    Ok(signed_in(&st, &token, CurrentUser { id: user_id, email }))
}

pub async fn me(user: CurrentUser) -> Json<CurrentUser> {
    Json(user)
}

pub async fn logout(
    State(st): State<AppState>,
    headers: HeaderMap,
) -> AppResult<impl IntoResponse> {
    if let Some(token) = session::read_cookie(&headers) {
        session::delete(&st.pool, &token).await?;
    }
    Ok((
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, session::clear_cookie(st.secure_cookies))],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_rules() {
        for ok in ["482913", "120934", "000123", "909090"] {
            assert!(check_new_pin(ok).is_ok(), "{ok}");
        }
        for bad in [
            "12345",
            "1234567",
            "12a456",
            "",
            "000000",
            "777777",
            "123456",
            "456789",
            "987654",
            "543210",
            "１２３４５６",
        ] {
            assert!(check_new_pin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn email_rules() {
        for ok in ["a@b.co", " Alice.S@example.com ", "x+tag@sub.example.org"] {
            assert!(clean_email(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "plain",
            "@example.com",
            "a@",
            "a@b",
            "a@.com",
            "a@b.",
            "a b@c.com",
            "a@b@c.com",
        ] {
            assert!(clean_email(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn hash_roundtrip() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let h = hash_pin("482913".into()).await.unwrap();
            assert!(h.starts_with("$argon2id$"));
            assert!(pin_matches("482913".into(), h.clone()).await.unwrap());
            assert!(!pin_matches("482914".into(), h).await.unwrap());
        });
    }
}
