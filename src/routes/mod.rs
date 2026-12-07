mod auth;
mod events;
mod templates;

use axum::{
    Router,
    extract::State,
    http::header,
    middleware,
    response::{Html, IntoResponse},
    routing::{delete, get, post},
};
use sqlx::PgPool;

use crate::{error::AppResult, session, state::AppState};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/app.js", get(app_js))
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
