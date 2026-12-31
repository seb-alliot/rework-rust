//! A form as the list reads it: its questions and its look, the heavy part of the
//! row, stay in the database.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::DerivePartialModel,
};

use entities_questionnaires::custom_form as form;

/// The columns of a form but those of `FormContent`.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "form::Entity")]
pub(super) struct Listed {
    id: String,
    guild_id: String,
    name: String,
    description: Option<String>,
    is_active: bool,
    is_recruitment: bool,
    requires_discord_auth: bool,
    max_submissions_per_user: Option<i32>,
    closes_at: Option<NaiveDateTime>,
    max_submissions: Option<i32>,
    hierarchy_id: Option<String>,
    recruitment_flow: Option<Value>,
    max_pending_candidatures: Option<i32>,
    max_accepted_candidatures: Option<i32>,
    accepted_cap_mode: String,
    auto_closed_reason: Option<String>,
    created_at: NaiveDateTime,
    updated_at: NaiveDateTime,
}

impl From<Listed> for form::Model {
    /// The columns not read are empty: the list takes them out of its answer.
    fn from(form: Listed) -> Self {
        Self {
            id: form.id,
            guild_id: form.guild_id,
            name: form.name,
            description: form.description,
            is_active: form.is_active,
            is_recruitment: form.is_recruitment,
            requires_discord_auth: form.requires_discord_auth,
            max_submissions_per_user: form.max_submissions_per_user,
            closes_at: form.closes_at,
            max_submissions: form.max_submissions,
            structure: Value::Null,
            theme: None,
            custom_css: None,
            hierarchy_id: form.hierarchy_id,
            recruitment_flow: form.recruitment_flow,
            max_pending_candidatures: form.max_pending_candidatures,
            max_accepted_candidatures: form.max_accepted_candidatures,
            accepted_cap_mode: form.accepted_cap_mode,
            accepted_count: 0,
            auto_closed_reason: form.auto_closed_reason,
            created_at: form.created_at,
            updated_at: form.updated_at,
        }
    }
}
