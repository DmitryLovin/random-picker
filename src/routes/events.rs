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
    model::{
        Event, EventPage, EventQuery, EventRow, LABEL_MAX_CHARS, PAGE_SIZE, PageQuery,
        QUICK_PICK_NAME, QuickPick, RunEvent, TemplateRow, clean_participants,
    },
    session::{CurrentUser, MaybeUser},
    spin_gif::{self, SpinInput},
    state::{AppState, GIF_CACHE_MAX},
};

// Every event query joins templates (LEFT: quick picks have none, and deleted
// templates are gone) for the template's current name.
macro_rules! cols {
    () => {
        "e.id, e.template_id, t.name AS template_name, e.name, e.label, e.randomed_at,
         e.participants, e.winner, e.archived_at"
    };
}
macro_rules! from {
    () => {
        " FROM events e LEFT JOIN templates t ON t.id = e.template_id "
    };
}
/// The list filters; every one is optional ($2 template, $3 participant, $4 winner).
macro_rules! filter {
    () => {
        " WHERE e.user_id = $1
           AND ($2::uuid IS NULL OR e.template_id = $2)
           AND ($3::text IS NULL OR $3 = ANY(e.participants))
           AND ($4::text IS NULL OR e.winner = $4)"
    };
}
/// Columns for `INSERT/UPDATE … RETURNING` (no join there; `template_name` is filled in after).
macro_rules! returning {
    () => {
        " RETURNING e.id, e.template_id, e.name, e.label, e.randomed_at,
          e.participants, e.winner, e.archived_at"
    };
}

/// Trims the label; empty means none.
fn clean_label(label: Option<String>) -> AppResult<Option<String>> {
    let label = label.map(|l| l.trim().to_owned()).filter(|l| !l.is_empty());
    if label
        .as_ref()
        .is_some_and(|l| l.chars().count() > LABEL_MAX_CHARS)
    {
        return Err(AppError::bad(format!(
            "label must be at most {LABEL_MAX_CHARS} characters"
        )));
    }
    Ok(label)
}

fn pick_winner(participants: &[String]) -> String {
    participants[rand::random_range(0..participants.len())].clone()
}

/// Runs a template: copies its name and participants, picks a random winner
/// and stores the result as a new event, with an optional label.
pub async fn run(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(template_id): Path<Uuid>,
    body: Option<Json<RunEvent>>,
) -> AppResult<(StatusCode, Json<Event>)> {
    let label = clean_label(body.and_then(|Json(b)| b.label))?;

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
    let winner = pick_winner(&template.participants);

    let mut row: EventRow = sqlx::query_as(concat!(
        "INSERT INTO events AS e (template_id, user_id, name, label, participants, winner)
         VALUES ($1, $2, $3, $4, $5, $6)",
        returning!()
    ))
    .bind(template.id)
    .bind(user.id)
    .bind(&template.name)
    .bind(label)
    .bind(&template.participants)
    .bind(winner)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    row.template_name = Some(template.name);
    Ok((StatusCode::CREATED, Json(row.into())))
}

/// A quick pick: a one-shot event from a list of participants, no template.
pub async fn quick(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Json(body): Json<QuickPick>,
) -> AppResult<(StatusCode, Json<Event>)> {
    let label = clean_label(body.label)?;
    let participants = clean_participants(body.participants);
    if participants.len() < 2 {
        return Err(AppError::bad("add at least two participants"));
    }
    let winner = pick_winner(&participants);
    let row: EventRow = sqlx::query_as(concat!(
        "INSERT INTO events AS e (template_id, user_id, name, label, participants, winner)
         VALUES (NULL, $1, $2, $3, $4, $5)",
        returning!()
    ))
    .bind(user.id)
    .bind(QUICK_PICK_NAME)
    .bind(label)
    .bind(&participants)
    .bind(winner)
    .fetch_one(&pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row.into())))
}

#[derive(sqlx::FromRow)]
struct Counts {
    active: i64,
    archived: i64,
}

/// One page of the user's events, newest first, plus the tab counts.
/// The filters are optional.
async fn page_of(
    pool: &PgPool,
    user: &CurrentUser,
    template_id: Option<Uuid>,
    participant: Option<String>,
    winner: Option<String>,
    archived: bool,
    page: Option<i64>,
) -> AppResult<EventPage> {
    let counts: Counts = sqlx::query_as(concat!(
        "SELECT count(*) FILTER (WHERE e.archived_at IS NULL) AS active,
                count(*) FILTER (WHERE e.archived_at IS NOT NULL) AS archived
         FROM events e",
        filter!()
    ))
    .bind(user.id)
    .bind(template_id)
    .bind(&participant)
    .bind(&winner)
    .fetch_one(pool)
    .await?;
    let total = if archived {
        counts.archived
    } else {
        counts.active
    };
    // past the end: the last page (a page can empty out after archiving)
    let last = ((total + PAGE_SIZE - 1) / PAGE_SIZE).max(1);
    let page = page.unwrap_or(1).clamp(1, last);

    let rows: Vec<EventRow> = sqlx::query_as(concat!(
        "SELECT ",
        cols!(),
        from!(),
        filter!(),
        " AND (e.archived_at IS NOT NULL) = $5
         ORDER BY e.randomed_at DESC
         LIMIT $6 OFFSET $7"
    ))
    .bind(user.id)
    .bind(template_id)
    .bind(participant)
    .bind(winner)
    .bind(archived)
    .bind(PAGE_SIZE)
    .bind((page - 1) * PAGE_SIZE)
    .fetch_all(pool)
    .await?;
    Ok(EventPage {
        events: rows.into_iter().map(Into::into).collect(),
        total,
        active: counts.active,
        archived: counts.archived,
        page,
        page_size: PAGE_SIZE,
    })
}

/// All of the user's events (every template, quick picks, deleted templates).
pub async fn list(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Query(q): Query<EventQuery>,
) -> AppResult<Json<EventPage>> {
    Ok(Json(
        page_of(
            &pool,
            &user,
            q.template_id,
            q.participant,
            q.winner,
            q.archived,
            q.page,
        )
        .await?,
    ))
}

/// History of one of the user's templates.
pub async fn list_for_template(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(template_id): Path<Uuid>,
    Query(q): Query<PageQuery>,
) -> AppResult<Json<EventPage>> {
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
    Ok(Json(
        page_of(
            &pool,
            &user,
            Some(template_id),
            None,
            None,
            q.archived,
            q.page,
        )
        .await?,
    ))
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
    /// True when the viewer owns the event (may archive it, pick again).
    mine: bool,
}

/// Public: anyone with the link can see an event, archived ones too.
pub async fn get(
    State(pool): State<PgPool>,
    MaybeUser(viewer): MaybeUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<EventView>> {
    let row: EventWithOwner = sqlx::query_as(concat!(
        "SELECT ",
        cols!(),
        ", COALESCE(e.user_id = $2, false) AS mine",
        from!(),
        "WHERE e.id = $1"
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

/// Archives one of the user's events (the soft delete). One-way: an archived
/// event can't be brought back. Archiving twice keeps the first time.
pub async fn archive(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Event>> {
    let res = sqlx::query(
        "UPDATE events SET archived_at = COALESCE(archived_at, now())
         WHERE id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .execute(&pool)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("event"));
    }
    let row = find(&pool, id).await?.ok_or(AppError::NotFound("event"))?;
    Ok(Json(row.into()))
}

/// One event by id, no ownership check (events are public by link, archived ones too).
pub async fn find(pool: &PgPool, id: Uuid) -> AppResult<Option<EventRow>> {
    Ok(
        sqlx::query_as(concat!("SELECT ", cols!(), from!(), "WHERE e.id = $1"))
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Public: the result as a 1200×630 PNG, the image link previews show (og:image).
pub async fn card_png(
    State(pool): State<PgPool>,
    Path(id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let row = find(&pool, id).await?.ok_or(AppError::NotFound("event"))?;
    let png = tokio::task::spawn_blocking(move || {
        card::render(&CardInput {
            template: row.kicker(),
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
                    subtitle: row.label.as_ref().map(|_| row.kicker()),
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
