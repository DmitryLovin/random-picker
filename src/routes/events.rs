//! Events. Viewing one event by id is public; everything else is limited to
//! the owner of the event's template.

use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{StatusCode, header},
    response::IntoResponse,
};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    card::{self, CardInput},
    error::{AppError, AppResult},
    model::{Event, EventQuery, EventRow, LABEL_MAX_CHARS, RunEvent, TemplateRow},
    session::{CurrentUser, MaybeUser},
    spin_gif::{self, SpinInput},
    state::{AppState, GIF_CACHE_MAX},
};

macro_rules! cols {
    () => {
        "e.id, e.template_id, e.name, e.label, e.randomed_at, e.participants, e.winner"
    };
}

/// Runs a template: copies its name and participants, picks a random winner
/// and stores the result as a new event, with an optional label.
pub async fn run(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(template_id): Path<Uuid>,
    body: Option<Json<RunEvent>>,
) -> AppResult<(StatusCode, Json<Event>)> {
    let label = body
        .and_then(|Json(b)| b.label)
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty());
    if label
        .as_ref()
        .is_some_and(|l| l.chars().count() > LABEL_MAX_CHARS)
    {
        return Err(AppError::bad(format!(
            "label must be at most {LABEL_MAX_CHARS} characters"
        )));
    }

    let mut tx = pool.begin().await?;
    // Lock the template row so an edit can't slip in between reading and running.
    let template: TemplateRow = sqlx::query_as(
        "SELECT id, name, participants, created_at FROM templates
         WHERE id = $1 AND user_id = $2 FOR SHARE",
    )
    .bind(template_id)
    .bind(user.id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(AppError::NotFound("template"))?;

    if template.participants.is_empty() {
        return Err(AppError::bad("template has no participants"));
    }
    let winner = template.participants[rand::random_range(0..template.participants.len())].clone();

    let row: EventRow = sqlx::query_as(concat!(
        "INSERT INTO events AS e (template_id, name, label, participants, winner)
         VALUES ($1, $2, $3, $4, $5) RETURNING ",
        cols!()
    ))
    .bind(template.id)
    .bind(&template.name)
    .bind(label)
    .bind(&template.participants)
    .bind(winner)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row.into())))
}

/// The user's events, newest first; every filter is optional.
pub async fn list(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Query(q): Query<EventQuery>,
) -> AppResult<Json<Vec<Event>>> {
    let rows: Vec<EventRow> = sqlx::query_as(concat!(
        "SELECT ",
        cols!(),
        " FROM events e JOIN templates t ON t.id = e.template_id
         WHERE t.user_id = $1
           AND ($2::uuid IS NULL OR e.template_id = $2)
           AND ($3::text IS NULL OR $3 = ANY(e.participants))
           AND ($4::text IS NULL OR e.winner = $4)
         ORDER BY e.randomed_at DESC"
    ))
    .bind(user.id)
    .bind(q.template_id)
    .bind(q.participant)
    .bind(q.winner)
    .fetch_all(&pool)
    .await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// History of one of the user's templates, newest first.
pub async fn list_for_template(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(template_id): Path<Uuid>,
) -> AppResult<Json<Vec<Event>>> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM templates WHERE id = $1 AND user_id = $2)",
    )
    .bind(template_id)
    .bind(user.id)
    .fetch_one(&pool)
    .await?;
    if !exists {
        return Err(AppError::NotFound("template"));
    }
    let rows: Vec<EventRow> = sqlx::query_as(concat!(
        "SELECT ",
        cols!(),
        " FROM events e WHERE e.template_id = $1 ORDER BY e.randomed_at DESC"
    ))
    .bind(template_id)
    .fetch_all(&pool)
    .await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[derive(sqlx::FromRow)]
struct EventWithOwner {
    #[sqlx(flatten)]
    event: EventRow,
    mine: bool,
}

#[derive(Serialize)]
pub struct EventView {
    #[serde(flatten)]
    event: Event,
    /// True when the viewer owns the template (may pick again, see history).
    mine: bool,
}

/// Public: anyone with the link can see an event.
pub async fn get(
    State(pool): State<PgPool>,
    MaybeUser(viewer): MaybeUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<EventView>> {
    let row: EventWithOwner = sqlx::query_as(concat!(
        "SELECT ",
        cols!(),
        ", COALESCE(t.user_id = $2, false) AS mine
         FROM events e JOIN templates t ON t.id = e.template_id
         WHERE e.id = $1"
    ))
    .bind(id)
    .bind(viewer.map(|u| u.id))
    .fetch_optional(&pool)
    .await?
    .ok_or(AppError::NotFound("event"))?;
    Ok(Json(EventView {
        event: row.event.into(),
        mine: row.mine,
    }))
}

pub async fn remove(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let res = sqlx::query(
        "DELETE FROM events e USING templates t
         WHERE e.id = $1 AND t.id = e.template_id AND t.user_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .execute(&pool)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("event"));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// One event by id, no ownership check (events are public by link).
pub async fn find(pool: &PgPool, id: Uuid) -> AppResult<Option<EventRow>> {
    Ok(sqlx::query_as(concat!(
        "SELECT ",
        cols!(),
        " FROM events e WHERE e.id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?)
}

/// Public: the result as a 1200×630 PNG, the image link previews show (og:image).
pub async fn card_png(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let row = find(&pool, id).await?.ok_or(AppError::NotFound("event"))?;
    let png = tokio::task::spawn_blocking(move || {
        card::render(&CardInput {
            template: &row.name,
            title: row.label.as_deref().unwrap_or(&row.name),
            winner: &row.winner,
        })
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
    .map_err(AppError::Internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::CACHE_CONTROL, "public, max-age=86400"),
        ],
        png,
    ))
}

/// Public: the event as an animated spinning-reel GIF (spin, then the winner).
pub async fn spin_gif(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let row = find(&st.pool, id)
        .await?
        .ok_or(AppError::NotFound("event"))?;

    // The winner is part of the key so a corrected winner gives a new GIF.
    let key = format!("{}|{}", row.id, row.winner);
    let cached = st.gif_cache.lock().expect("gif cache").get(&key).cloned();
    let bytes = match cached {
        Some(b) => b,
        None => {
            let _slot = st
                .gif_slots
                .acquire()
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;
            let rendered = tokio::task::spawn_blocking(move || {
                let title = row.label.as_deref().unwrap_or(&row.name);
                spin_gif::render(&SpinInput {
                    id: row.id,
                    title,
                    subtitle: row.label.as_ref().map(|_| row.name.as_str()),
                    participants: &row.participants,
                    winner: &row.winner,
                })
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))?
            .map_err(AppError::Internal)?;
            let bytes = Bytes::from(rendered);
            let mut cache = st.gif_cache.lock().expect("gif cache");
            if cache.len() >= GIF_CACHE_MAX {
                cache.clear();
            }
            cache.insert(key, bytes.clone());
            bytes
        }
    };
    Ok((
        [
            (header::CONTENT_TYPE, "image/gif"),
            (header::CACHE_CONTROL, "public, max-age=300"),
        ],
        bytes,
    ))
}
