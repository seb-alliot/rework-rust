//! `POST /staff/resignations/{resignation_id}/ticket`: a channel to talk a resignation
//! over before deciding.
use runique::{
    prelude::{serde_json::json, *},
    translation::{Lang, t},
};

use super::resignation_changes::{ResignationInPath, asked_on};
use crate::{enter, refused};
use base_database::db::now;
use base_discord::{
    requests::{
        changes::Target,
        messages::{Embed, Message, post},
    },
    rights::permissions::{READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL},
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        server::{ask_user, kind, server},
    },
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_servers::guild;
use entities_team::staff_resignation::{ActiveModel, Column, Entity, ResignationStatus};
use guild_core::{access::InGuild, language, network::data_server_of};

const TALKS: u128 = VIEW_CHANNEL | SEND_MESSAGES | READ_MESSAGE_HISTORY;
const LONGEST_NAME: usize = 30;
const BLUE: u32 = 0x58_65F2;

/// For administrators.
pub async fn open(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ResignationInPath { resignation_id }): Path<ResignationInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server_of(db, guild_id, Entity).await;
    let found = asked_on(db, &data_id, &resignation_id).await?;
    let Some((asked, asking)) = found else {
        let why = "api.resignation_not_found";
        return Err(refused(StatusCode::NOT_FOUND, why));
    };
    if asked.status != ResignationStatus::Pending {
        let why = "api.resignation_ticket_too_late";
        return Err(refused(StatusCode::CONFLICT, why));
    }
    if let Some(channel_id) = &asked.ticket_channel_id {
        return Err(already_open(channel_id));
    }
    let on_discord = server(guild_id).await.ok();
    if on_discord.is_none_or(|server| server.is_none()) {
        let why = "api.resignation_server_unavailable";
        return Err(refused(StatusCode::SERVICE_UNAVAILABLE, why));
    }

    let (category_id, staff_role_id) = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::TicketCategoryId,
            guild::Column::TicketStaffRoleId,
        ])
        .into_tuple::<(Option<String>, Option<String>)>()
        .one(db)
        .await?
        .unwrap_or_default();
    let is_known = matches!(ask_user(&asking.user_id).await, Ok(Some(_)));
    let user_id = is_known.then_some(asking.user_id.as_str());
    let name = asking.display_name.as_deref();
    let name = name.or(asking.username.as_deref());
    let name = name.unwrap_or(&asking.user_id);

    let mut rules = vec![NewRule::new(Target::Role(guild_id), 0, VIEW_CHANNEL)];
    if let Some(role_id) = staff_role_id.as_deref().filter(|id| !id.is_empty()) {
        rules.push(NewRule::new(Target::Role(role_id), TALKS, 0));
    }
    if let Some(user_id) = user_id {
        rules.push(NewRule::new(Target::Member(user_id), TALKS, 0));
    }
    let settings = ChannelSettings {
        name: Some(channel_name(name)),
        kind: Some(kind::TEXT),
        parent_id: category_id.filter(|id| !id.is_empty()),
        rules: Some(rules),
        ..ChannelSettings::default()
    };
    let lang = language::spoken_on(db, guild_id).await;
    let reason = lang.get("api.resignation_ticket_reason");
    let reason = reason.replace("{name}", name);
    let channel = channel_changes::create(guild_id, &settings, &reason).await;
    let channel = channel.map_err(|error| {
        tracing::warn!(%error, "salon de démission non créé");
        let why = "api.resignation_channel_not_created";
        refused(StatusCode::INTERNAL_SERVER_ERROR, why)
    })?;

    // Someone may have opened one meanwhile: theirs is kept.
    let kept = Entity::update_many()
        .set(ActiveModel {
            ticket_channel_id: Set(Some(channel.id.clone())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(resignation_id.as_str()))
        .filter(Column::TicketChannelId.is_null())
        .exec(db)
        .await;
    if !matches!(&kept, Ok(kept) if kept.rows_affected > 0) {
        if let Err(error) = channel_changes::remove(&channel.id, &reason).await {
            tracing::warn!(%error, "salon de démission en trop non supprimé");
        }
        kept?;
        let now_open = asked_on(db, &data_id, &resignation_id).await?;
        let channel_id = now_open.and_then(|(asked, _)| asked.ticket_channel_id);
        return Err(already_open(&channel_id.unwrap_or_default()));
    }

    let message = introduction(&lang, &asked.reason, name, &asked.id, user_id);
    if let Err(error) = post(&channel.id, &message).await {
        tracing::warn!(%error, "salon de démission sans présentation");
    }
    forget_server_at_once(&engine, guild_id).await;
    let answer = json!({ "ticketChannelId": channel.id, "channelName": channel.name });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

fn already_open(channel_id: &str) -> Failure {
    let why = json!({
        "error": t("api.resignation_ticket_already_open"),
        "ticketChannelId": channel_id,
    });
    Failure::Refused(StatusCode::CONFLICT, why)
}

/// `demission-` and the name of the member, as Discord names a channel.
fn channel_name(name: &str) -> String {
    let name: String = name
        .to_lowercase()
        .chars()
        .map(|letter| match letter {
            'a'..='z' | '0'..='9' => letter,
            _ => '-',
        })
        .collect();
    format!("demission-{}", cut_text(&name, LONGEST_NAME))
}

fn introduction(lang: &Lang, reason: &str, name: &str, id: &str, user_id: Option<&str>) -> Message {
    let text = lang.get("api.resignation_ticket_text");
    let text = text.replace("{name}", name).replace("{reason}", reason);
    let reference = lang.get("api.resignation_ticket_reference");
    let embed = Embed {
        title: lang.get("api.resignation_ticket_title").into_owned(),
        description: Some(text),
        color: BLUE,
        footer: Some(reference.replace("{id}", id)),
        ..Embed::default()
    };
    Message {
        content: user_id.map(|user_id| format!("<@{user_id}>")),
        ..Message::embed(embed)
    }
}
