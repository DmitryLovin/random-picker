mod auth;
mod events;
mod templates;

use std::sync::LazyLock;

use axum::{
    Router,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    middleware,
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{error::AppResult, session, state::AppState};

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/e/{id}", get(event_page).with_state(state.clone()))
        .route("/app.js", get(app_js))
        .route("/favicon.svg", get(favicon))
        .route("/fonts/{file}", get(font))
        .nest("/api", api(state))
}

// The frontend is compiled into the binary: one page with hash routing.
// The script URL carries the version, so a new release is never served an old
// app.js from a cache (Cloudflare keeps .js files for hours).
const VERSION: &str = env!("CARGO_PKG_VERSION");

const DEFAULT_META: &str = r#"<meta name="description" content="Pick who's next from a list of people.">
  <meta property="og:site_name" content="whosnext">
  <meta property="og:type" content="website">
  <meta property="og:title" content="whosnext">
  <meta property="og:description" content="Pick who's next from a list of people.">"#;

/// index.html with `meta` in place of the `<!--meta-->` marker and a versioned script URL.
fn page(title: &str, meta: &str) -> String {
    include_str!("../../static/index.html")
        .replace(
            "<title>whosnext</title>",
            &format!("<title>{title}</title>"),
        )
        .replace("<!--meta-->", meta)
        .replace(
            r#"<script src="/app.js">"#,
            &format!(r#"<script src="/app.js?v={VERSION}">"#),
        )
}

static INDEX: LazyLock<String> = LazyLock::new(|| page("whosnext", DEFAULT_META));

fn html(body: String) -> Response {
    ([(header::CACHE_CONTROL, "no-cache")], Html(body)).into_response()
}

async fn index() -> Response {
    html(INDEX.clone())
}

/// Escapes text for an HTML attribute or element.
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// `https://host` as the visitor sees it (nginx passes X-Forwarded-Proto).
fn base_url(headers: &HeaderMap) -> String {
    let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
    let proto = get("x-forwarded-proto").unwrap_or("http");
    let host = get("host").unwrap_or("localhost");
    format!("{proto}://{host}")
}

/// A shareable event link: the same page, with Open Graph tags so chat apps
/// (Telegram, Slack, Discord, …) show the title, the winner and a result card.
async fn event_page(
    State(pool): State<PgPool>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let event = match Uuid::parse_str(&id) {
        Ok(id) => crate::routes::events::find(&pool, id)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!("event page {id}: {e}");
                None
            }),
        Err(_) => None,
    };
    // unknown id: the plain page; the frontend shows "event not found"
    let Some(ev) = event else {
        return html(INDEX.clone());
    };
    let base = base_url(&headers);
    let title = ev.label.as_deref().unwrap_or(&ev.name);
    let people = match ev.participants.len() {
        1 => "1 participant".to_owned(),
        n => format!("{n} participants"),
    };
    let description = if ev.label.is_some() {
        format!("Winner: {} · {} · {people}", ev.winner, ev.kicker())
    } else {
        format!("Winner: {} · {people}", ev.winner)
    };
    let (title, description) = (esc(title), esc(&description));
    let url = format!("{base}/e/{}", ev.id);
    let image = format!("{base}/api/events/{}/card.png", ev.id);
    let meta = format!(
        r#"<meta name="description" content="{description}">
  <meta property="og:site_name" content="whosnext">
  <meta property="og:type" content="website">
  <meta property="og:title" content="{title}">
  <meta property="og:description" content="{description}">
  <meta property="og:url" content="{url}">
  <meta property="og:image" content="{image}">
  <meta property="og:image:type" content="image/png">
  <meta property="og:image:width" content="1200">
  <meta property="og:image:height" content="630">
  <meta property="og:image:alt" content="{title}: {description}">
  <meta name="twitter:card" content="summary_large_image">"#
    );
    html(page(&format!("{title} · whosnext"), &meta))
}

async fn app_js() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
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
        .route("/events", get(events::list).post(events::quick))
        .route("/events/{id}", get(events::get))
        .route("/events/{id}/archive", post(events::archive))
        .route("/events/{id}/spin.gif", get(events::spin_gif)) // public
        .route("/events/{id}/card.png", get(events::card_png)) // public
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
