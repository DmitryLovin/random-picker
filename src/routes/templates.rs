//! Templates of the signed-in user. Every query is limited to `user_id`.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    model::{
        AddParticipant, CreateTemplate, Template, TemplateRow, UpdateTemplate, clean_participants,
    },
    session::CurrentUser,
};

macro_rules! cols {
    () => {
        "id, name, participants, created_at"
    };
}

fn clean_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::bad("name must not be empty"));
    }
    Ok(name.to_owned())
}

pub async fn list(State(pool): State<PgPool>, user: CurrentUser) -> AppResult<Json<Vec<Template>>> {
    let rows: Vec<TemplateRow> = sqlx::query_as(concat!(
        "SELECT ",
        cols!(),
        " FROM templates WHERE user_id = $1 ORDER BY name, created_at"
    ))
    .bind(user.id)
    .fetch_all(&pool)
    .await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

pub async fn get(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Template>> {
    let row: TemplateRow = sqlx::query_as(concat!(
        "SELECT ",
        cols!(),
        " FROM templates WHERE id = $1 AND user_id = $2"
    ))
    .bind(id)
    .bind(user.id)
    .fetch_optional(&pool)
    .await?
    .ok_or(AppError::NotFound("template"))?;
    Ok(Json(row.into()))
}

pub async fn create(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Json(body): Json<CreateTemplate>,
) -> AppResult<(StatusCode, Json<Template>)> {
    let row: TemplateRow = sqlx::query_as(concat!(
        "INSERT INTO templates (name, participants, user_id) VALUES ($1, $2, $3) RETURNING ",
        cols!()
    ))
    .bind(clean_name(&body.name)?)
    .bind(clean_participants(body.participants))
    .bind(user.id)
    .fetch_one(&pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row.into())))
}

pub async fn update(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateTemplate>,
) -> AppResult<Json<Template>> {
    let name = body.name.as_deref().map(clean_name).transpose()?;
    let row: TemplateRow = sqlx::query_as(concat!(
        "UPDATE templates SET
             name         = COALESCE($3, name),
             participants = COALESCE($4, participants)
         WHERE id = $1 AND user_id = $2 RETURNING ",
        cols!()
    ))
    .bind(id)
    .bind(user.id)
    .bind(name)
    .bind(body.participants.map(clean_participants))
    .fetch_optional(&pool)
    .await?
    .ok_or(AppError::NotFound("template"))?;
    Ok(Json(row.into()))
}

/// Deletes the template. Its events stay (they show as "Deleted template").
pub async fn remove(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let res = sqlx::query("DELETE FROM templates WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("template"));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_participant(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(body): Json<AddParticipant>,
) -> AppResult<Json<Template>> {
    let name = body.name.trim();
    if name.is_empty() {
        return Err(AppError::bad("participant name must not be empty"));
    }
    // Keep the array a sorted set: append, then dedupe and sort.
    let row: TemplateRow = sqlx::query_as(concat!(
        "UPDATE templates SET participants = ARRAY(
             SELECT DISTINCT p FROM unnest(array_append(participants, $3)) AS p ORDER BY p
         )
         WHERE id = $1 AND user_id = $2 RETURNING ",
        cols!()
    ))
    .bind(id)
    .bind(user.id)
    .bind(name)
    .fetch_optional(&pool)
    .await?
    .ok_or(AppError::NotFound("template"))?;
    Ok(Json(row.into()))
}

pub async fn remove_participant(
    State(pool): State<PgPool>,
    user: CurrentUser,
    Path((id, name)): Path<(Uuid, String)>,
) -> AppResult<Json<Template>> {
    let row: TemplateRow = sqlx::query_as(concat!(
        "UPDATE templates SET participants = array_remove(participants, $3)
         WHERE id = $1 AND user_id = $2 RETURNING ",
        cols!()
    ))
    .bind(id)
    .bind(user.id)
    .bind(name)
    .fetch_optional(&pool)
    .await?
    .ok_or(AppError::NotFound("template"))?;
    Ok(Json(row.into()))
}
