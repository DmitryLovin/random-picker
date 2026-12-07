use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A reusable setup: a name and a set of participants.
#[derive(Debug, Serialize)]
pub struct Template {
    pub id: Uuid,
    pub name: String,
    pub participants: BTreeSet<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
pub struct TemplateRow {
    pub id: Uuid,
    pub name: String,
    pub participants: Vec<String>,
    pub created_at: DateTime<Utc>,
}

impl From<TemplateRow> for Template {
    fn from(r: TemplateRow) -> Self {
        Template {
            id: r.id,
            name: r.name,
            participants: r.participants.into_iter().collect(),
            created_at: r.created_at,
        }
    }
}

/// One run of a template, with a copy of what the template held at that moment.
#[derive(Debug, Serialize)]
pub struct Event {
    pub id: Uuid,
    pub template_id: Uuid,
    pub name: String,
    pub label: Option<String>,
    pub randomed_at: DateTime<Utc>,
    pub participants: BTreeSet<String>,
    pub winner: String,
}

#[derive(sqlx::FromRow)]
pub struct EventRow {
    pub id: Uuid,
    pub template_id: Uuid,
    pub name: String,
    pub label: Option<String>,
    pub randomed_at: DateTime<Utc>,
    pub participants: Vec<String>,
    pub winner: String,
}

impl From<EventRow> for Event {
    fn from(r: EventRow) -> Self {
        Event {
            id: r.id,
            template_id: r.template_id,
            name: r.name,
            label: r.label,
            randomed_at: r.randomed_at,
            participants: r.participants.into_iter().collect(),
            winner: r.winner,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateTemplate {
    pub name: String,
    #[serde(default)]
    pub participants: BTreeSet<String>,
}

/// Only the fields given are changed.
#[derive(Debug, Deserialize)]
pub struct UpdateTemplate {
    pub name: Option<String>,
    pub participants: Option<BTreeSet<String>>,
}

/// Body of `POST /templates/{id}/events`; the whole body is optional.
#[derive(Debug, Default, Deserialize)]
pub struct RunEvent {
    pub label: Option<String>,
}

pub const LABEL_MAX_CHARS: usize = 200;

#[derive(Debug, Deserialize)]
pub struct AddParticipant {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct EventQuery {
    pub template_id: Option<Uuid>,
    /// Only events this participant took part in.
    pub participant: Option<String>,
    /// Only events this participant won.
    pub winner: Option<String>,
}

/// Trims names, drops empty ones; the set removes duplicates and sorts.
pub fn clean_participants(set: BTreeSet<String>) -> Vec<String> {
    set.into_iter()
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}
