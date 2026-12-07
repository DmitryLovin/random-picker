mod auth;
mod events;
mod templates;

use axum::{
    Router,
    extract::{Path, State},
    http::{StatusCode, header},
    middleware,
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
};
use sqlx::PgPool;

use crate::{error::AppResult, session, state::AppState};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/app.js", get(app_js))
        .route("/favicon.svg", get(favicon))
        .route("/fonts/{file}", get(font))
        .nest("/api", api(state))
}

// The frontend is compiled into the binary: one page with hash routing.
async fn index() -> Html<&'static str> {
    Html(include_str!("../../static/index.html"))
}

async fn app_js() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        include_str!("../../static/app.js"),
    )
}

async fn favicon() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "image/svg+xml"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        include_str!("../../static/favicon.svg"),
    )
}

// Web fonts, also compiled in (SIL Open Font License, see assets/fonts/web).
async fn font(Path(file): Path<String>) -> Response {
    let bytes: &'static [u8] = match file.as_str() {
        "bricolage-latin.woff2" => include_bytes!("../../assets/fonts/web/bricolage-latin.woff2"),
        "bricolage-latin-ext.woff2" => {
            include_bytes!("../../assets/fonts/web/bricolage-latin-ext.woff2")
        }
        "jetbrains-mono-latin.woff2" => {
            include_bytes!("../../assets/fonts/web/jetbrains-mono-latin.woff2")
        }
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    (
        [
            (header::CONTENT_TYPE, "font/woff2"),
            (header::CACHE_CONTROL, "public, max-age=2592000"),
        ],
        bytes,
    )
        .into_response()
}

fn api(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        // auth
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        // templates (signed in)
        .route("/templates", get(templates::list).post(templates::create))
        .route(
            "/templates/{id}",
            get(templates::get)
                .patch(templates::update)
                .delete(templates::remove),
        )
        .route(
            "/templates/{id}/participants",
            post(templates::add_participant),
        )
        .route(
            "/templates/{id}/participants/{name}",
            delete(templates::remove_participant),
        )
        .route(
            "/templates/{id}/events",
            get(events::list_for_template).post(events::run),
        )
        // events (GET /events/{id} is public)
        .route("/events", get(events::list))
        .route("/events/{id}", get(events::get).delete(events::remove))
        .route("/events/{id}/spin.gif", get(events::spin_gif)) // public
        .layer(middleware::from_fn_with_state(
            state.clone(),
            session::layer,
        ))
        .with_state(state)
}

async fn health(State(pool): State<PgPool>) -> AppResult<&'static str> {
    sqlx::query("SELECT 1").execute(&pool).await?;
    Ok("ok")
}
