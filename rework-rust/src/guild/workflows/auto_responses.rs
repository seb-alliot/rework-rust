//! `GET /triggers`: the automatic answers of a server, what the workflows
//! replaced. They are read whether the workflows run or not.
use runique::{
    prelude::{
        Serialize,
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::WORKFLOWS;
use base_discord::{DiscordError, server_content::expressions};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_automations::auto_response::{Entity, Model};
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

pub(super) fn answer_as_json(answer: &Model) -> ShownAnswer<'_> {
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
    check_seen(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let answers = search!(Entity => GuildId eq data_id, desc CreatedAt)
        .all(db)
        .await?;
    let list: Vec<_> = answers.iter().map(answer_as_json).collect();
    Ok(Json(ListAnswer { list }).into_response())
}

/// `GET /triggers/emojis`: those of the server, for the reactions. None when the bot
/// can't see it.
pub async fn read_emojis(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    check_seen(&engine.db, &member).await?;
    let emojis = match expressions::emojis(&member.guild_id).await {
        Err(DiscordError::Refused(403 | 404)) => Vec::new(),
        emojis => emojis?,
    };
    let emojis: Vec<Value> = emojis
        .iter()
        .map(|emoji| {
            json!({
                "id": emoji.id,
                "name": emoji.name,
                "animated": emoji.animated,
                "url": emoji.address(),
            })
        })
        .collect();
    Ok(Json(json!({ "emojis": emojis })).into_response())
}

async fn check_seen(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of_any_module(db, member).await?.rights(WORKFLOWS);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        Err(sections::closed(WORKFLOWS))
    }
}
