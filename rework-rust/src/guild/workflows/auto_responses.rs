//! `GET /triggers`: the automatic answers of a server, what the workflows
//! replaced. They are read whether the workflows run or not.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::WORKFLOWS;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::auto_response::{Column, Entity, Model},
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
};

fn shown(answer: &Model) -> Value {
    let list = |ids: &Option<Vec<String>>| ids.clone().unwrap_or_default();
    json!({
        "id": answer.id,
        "guildId": answer.guild_id,
        "triggerType": answer.trigger_type,
        "trigger": answer.trigger,
        "response": answer.response,
        "matchType": answer.match_type,
        "enabled": answer.enabled,
        "roleIdToAdd": answer.role_id_to_add,
        "roleIdToRemove": answer.role_id_to_remove,
        "deleteTrigger": answer.delete_trigger,
        "closeTicket": answer.close_ticket,
        "rejectForm": answer.reject_form,
        "allowedRoleIds": list(&answer.allowed_role_ids),
        "bannedRoleIds": list(&answer.banned_role_ids),
        "allowedChannelIds": list(&answer.allowed_channel_ids),
        "bannedChannelIds": list(&answer.banned_channel_ids),
        "formId": answer.form_id,
        "formQuestionLabel": answer.form_question_label,
        "ticketTypeId": answer.ticket_type_id,
        "ticketQuestionLabel": answer.ticket_question_label,
        "reactions": list(&answer.reactions),
        "actions": answer.actions,
        "responseDestination": answer.response_destination,
        "responseChannelId": answer.response_channel_id,
        "relayToStaffServer": answer.relay_to_staff_server,
        "cooldownSeconds": answer.cooldown_seconds,
        "cooldownScope": answer.cooldown_scope,
        "usageCount": answer.usage_count,
        "lastUsedAt": answer.last_used_at.as_ref().map(iso_date),
        "createdAt": iso_date(&answer.created_at),
    })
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
    let list: Vec<Value> = answers.iter().map(shown).collect();
    Ok(Json(json!({ "list": list })).into_response())
}
