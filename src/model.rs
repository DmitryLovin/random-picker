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

/// One run of a template, with a copy of what the template held at that moment,
/// or a quick pick (no template).
#[derive(Debug, Serialize)]
pub struct Event {
    pub id: Uuid,
    /// `null` for a quick pick. Kept when the template is deleted.
    pub template_id: Option<Uuid>,
    /// The template's current name; `null` for a quick pick or a deleted template.
    pub template_name: Option<String>,
    /// The template name when the event was run ("Quick pick" for quick picks).
    pub name: String,
    pub label: Option<String>,
    pub randomed_at: DateTime<Utc>,
    pub participants: BTreeSet<String>,
    pub winner: String,
    /// Set when the event was archived (the soft delete); `null` while active.
    pub archived_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
pub struct EventRow {
    pub id: Uuid,
    pub template_id: Option<Uuid>,
    /// From a `LEFT JOIN templates`; absent in queries without the join.
    #[sqlx(default)]
    pub template_name: Option<String>,
    pub name: String,
    pub label: Option<String>,
    pub randomed_at: DateTime<Utc>,
    pub participants: Vec<String>,
    pub winner: String,
    pub archived_at: Option<DateTime<Utc>>,
}

impl EventRow {
    /// The small line above the title: the template name, or "One-shot".
    pub fn kicker(&self) -> &str {
        if self.template_id.is_some() {
            &self.name
        } else {
            "One-shot"
        }
    }
}

impl From<EventRow> for Event {
    fn from(r: EventRow) -> Self {
        Event {
            id: r.id,
            template_id: r.template_id,
            template_name: r.template_name,
            name: r.name,
            label: r.label,
            randomed_at: r.randomed_at,
            participants: r.participants.into_iter().collect(),
            winner: r.winner,
            archived_at: r.archived_at,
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

/// Body of `POST /events`: a one-shot pick without a template.
#[derive(Debug, Deserialize)]
pub struct QuickPick {
    pub label: Option<String>,
    pub participants: BTreeSet<String>,
}

/// Name stored on quick-pick events.
pub const QUICK_PICK_NAME: &str = "Quick pick";

/// Events per page in the lists.
pub const PAGE_SIZE: i64 = 10;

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
    /// `true`: only archived events; otherwise only active ones.
    #[serde(default)]
    pub archived: bool,
    /// 1-based page of `PAGE_SIZE` events.
    pub page: Option<i64>,
}

/// `?archived=&page=` on a template's history.
#[derive(Debug, Default, Deserialize)]
pub struct PageQuery {
    #[serde(default)]
    pub archived: bool,
    pub page: Option<i64>,
}

/// One page of a list, with the counts the Active / Archived tabs show.
#[derive(Debug, Serialize)]
pub struct EventPage {
    pub events: Vec<Event>,
    /// Events in the shown tab (all pages).
    pub total: i64,
    pub active: i64,
    pub archived: i64,
    pub page: i64,
    pub page_size: i64,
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
