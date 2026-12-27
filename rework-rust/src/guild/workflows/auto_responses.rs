//! `GET /triggers`: the automatic answers of a server, what the workflows
//! replaced. They are read whether the workflows run or not.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::WORKFLOWS;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_automations::auto_response::{Column, Entity, Model};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAnswer<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub trigger_type: &'a str,
    pub trigger: &'a str,
    pub response: Option<&'a str>,
    pub match_type: &'a str,
    pub enabled: bool,
    pub role_id_to_add: Option<&'a str>,
    pub role_id_to_remove: Option<&'a str>,
    pub delete_trigger: bool,
    pub close_ticket: bool,
    pub reject_form: bool,
    pub allowed_role_ids: &'a [String],
    pub banned_role_ids: &'a [String],
    pub allowed_channel_ids: &'a [String],
    pub banned_channel_ids: &'a [String],
    pub form_id: Option<&'a str>,
    pub form_question_label: Option<&'a str>,
    pub ticket_type_id: Option<&'a str>,
    pub ticket_question_label: Option<&'a str>,
    pub reactions: &'a [String],
    pub actions: Option<&'a Value>,
    pub response_destination: &'a str,
    pub response_channel_id: Option<&'a str>,
    pub relay_to_staff_server: bool,
    pub cooldown_seconds: i32,
    pub cooldown_scope: &'a str,
    pub usage_count: i32,
    pub last_used_at: Option<String>,
    pub created_at: String,
}

fn answer_as_json(answer: &Model) -> ShownAnswer<'_> {
    ShownAnswer {
        id: &answer.id,
        guild_id: &answer.guild_id,
        trigger_type: &answer.trigger_type,
        trigger: &answer.trigger,
        response: answer.response.as_deref(),
        match_type: &answer.match_type,
        enabled: answer.enabled,
        role_id_to_add: answer.role_id_to_add.as_deref(),
        role_id_to_remove: answer.role_id_to_remove.as_deref(),
        delete_trigger: answer.delete_trigger,
        close_ticket: answer.close_ticket,
        reject_form: answer.reject_form,
        allowed_role_ids: answer.allowed_role_ids.as_deref().unwrap_or_default(),
        banned_role_ids: answer.banned_role_ids.as_deref().unwrap_or_default(),
        allowed_channel_ids: answer.allowed_channel_ids.as_deref().unwrap_or_default(),
        banned_channel_ids: answer.banned_channel_ids.as_deref().unwrap_or_default(),
        form_id: answer.form_id.as_deref(),
        form_question_label: answer.form_question_label.as_deref(),
        ticket_type_id: answer.ticket_type_id.as_deref(),
        ticket_question_label: answer.ticket_question_label.as_deref(),
        reactions: answer.reactions.as_deref().unwrap_or_default(),
        actions: answer.actions.as_ref(),
        response_destination: &answer.response_destination,
        response_channel_id: answer.response_channel_id.as_deref(),
        relay_to_staff_server: answer.relay_to_staff_server,
        cooldown_seconds: answer.cooldown_seconds,
        cooldown_scope: &answer.cooldown_scope,
        usage_count: answer.usage_count,
        last_used_at: answer.last_used_at.as_ref().map(iso_date),
        created_at: iso_date(&answer.created_at),
    }
}

#[derive(Serialize)]
pub struct ListAnswer<'a> {
    pub list: Vec<ShownAnswer<'a>>,
}

/// `GET /triggers`, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of_any_module(db, &member)
        .await?
        .rights(WORKFLOWS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(WORKFLOWS));
    }
    let data_id = data_server(db, &member.guild_id).await;

    let answers = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_desc(Column::CreatedAt)
        .all(db)
        .await?;
    let list: Vec<_> = answers.iter().map(answer_as_json).collect();
    Ok(Json(ListAnswer { list }).into_response())
}
