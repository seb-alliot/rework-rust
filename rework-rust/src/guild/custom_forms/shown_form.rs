//! A form, as the dashboard reads it.
use runique::prelude::{serde_json::Value, *};

use base_writing::format::iso_date;
use entities_questionnaires::custom_form as form;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownForm<'a> {
    id: &'a str,
    guild_id: &'a str,
    name: &'a str,
    description: Option<&'a str>,
    is_active: bool,
    is_recruitment: bool,
    requires_discord_auth: bool,
    max_submissions_per_user: Option<i32>,
    closes_at: Option<String>,
    max_submissions: Option<i32>,
    hierarchy_id: Option<&'a str>,
    recruitment_flow: Option<&'a Value>,
    max_pending_candidatures: Option<i32>,
    max_accepted_candidatures: Option<i32>,
    accepted_cap_mode: &'a str,
    auto_closed_reason: Option<&'a str>,
    created_at: String,
    updated_at: String,
    /// Absent from a list that isn't asked for it.
    #[serde(flatten)]
    content: Option<FormContent<'a>>,
}

/// The questions of a form, its look, and how many of its candidates were taken.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FormContent<'a> {
    structure: &'a Value,
    theme: Option<&'a Value>,
    custom_css: Option<&'a str>,
    accepted_count: i32,
}

/// A form as the dashboard reads it, here and with the event it is attached to.
pub fn form_as_json(form: &form::Model) -> ShownForm<'_> {
    ShownForm {
        content: Some(FormContent {
            structure: &form.structure,
            theme: form.theme.as_ref(),
            custom_css: form.custom_css.as_deref(),
            accepted_count: form.accepted_count,
        }),
        ..without_content(form)
    }
}

/// The same, as the list shows it unless it is asked for everything.
pub(super) fn without_content(form: &form::Model) -> ShownForm<'_> {
    ShownForm {
        id: &form.id,
        guild_id: &form.guild_id,
        name: &form.name,
        description: form.description.as_deref(),
        is_active: form.is_active,
        is_recruitment: form.is_recruitment,
        requires_discord_auth: form.requires_discord_auth,
        max_submissions_per_user: form.max_submissions_per_user,
        closes_at: form.closes_at.as_ref().map(iso_date),
        max_submissions: form.max_submissions,
        hierarchy_id: form.hierarchy_id.as_deref(),
        recruitment_flow: form.recruitment_flow.as_ref(),
        max_pending_candidatures: form.max_pending_candidatures,
        max_accepted_candidatures: form.max_accepted_candidatures,
        accepted_cap_mode: &form.accepted_cap_mode,
        auto_closed_reason: form.auto_closed_reason.as_deref(),
        created_at: iso_date(&form.created_at),
        updated_at: iso_date(&form.updated_at),
        content: None,
    }
}
