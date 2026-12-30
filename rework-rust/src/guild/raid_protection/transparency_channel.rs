//! `POST /raid-protection/transparency/channel`: a channel everyone reads and only the bot
//! writes in, for the recap of the moderation or its public journal.
// Bot: modTransparencyService.ts, `createReadOnlyChannel`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use crate::{Doing, enter, settings::tell_changed};
use base_database::{db::create_or_change, whole_row::whole_row};
use base_discord::{
    requests::changes::Target,
    rights::permissions::{
        ADD_REACTIONS, CREATE_PRIVATE_THREADS, CREATE_PUBLIC_THREADS, EMBED_LINKS, SEND_MESSAGES,
        SEND_MESSAGES_IN_THREADS, VIEW_CHANNEL,
    },
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        server,
    },
};
use base_web::{request::JsonBody, response::Failure};
use entities_protection::mod_transparency_config::{ActiveModel, Column, Model};
use guild_core::{
    access::{InGuild, Own},
    language,
    network::data_server,
};
use guild_moderation::bot_texts::said;

const REASON: &str = "Kotbo : salon de transparence de la modération";

/// What the channel is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Recap,
    PublicJournal,
}

impl Purpose {
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "recap" => Some(Self::Recap),
            "modlog" => Some(Self::PublicJournal),
            _ => None,
        }
    }
}

/// `{ target: "recap" | "modlog" }`
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let purpose = sent.get("target").and_then(Value::as_str);
    let purpose = purpose.and_then(Purpose::named);
    let purpose = purpose.unwrap_or(Purpose::PublicJournal);
    let (channel_id, saved) = create(&engine, &member, purpose).await?;
    let answer = json!({ "channelId": channel_id, "config": whole_row(&saved) });
    Ok(Json(answer).into_response())
}

pub async fn create(
    engine: &AEngine,
    member: &InGuild,
    purpose: Purpose,
) -> Result<(String, Model), Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();
    if server::server(guild_id).await?.is_none() {
        let why = t("api.audit_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let lang = language::spoken_on(db, guild_id).await;
    let bot_id = server::bot_id().await?;
    let writing = SEND_MESSAGES
        | SEND_MESSAGES_IN_THREADS
        | CREATE_PUBLIC_THREADS
        | CREATE_PRIVATE_THREADS
        | ADD_REACTIONS;
    let own = VIEW_CHANNEL | SEND_MESSAGES | EMBED_LINKS;
    let wanted = ChannelSettings {
        name: Some(said(lang, "mtr_channel_name", &[])),
        kind: Some(server::kind::TEXT),
        topic: Some(said(lang, "mtr_channel_topic", &[])),
        rules: Some(vec![
            // The role everybody has carries the identifier of the server.
            NewRule::new(Target::Role(guild_id), 0, writing),
            NewRule::new(Target::Member(&bot_id), own, 0),
        ]),
        ..ChannelSettings::default()
    };
    let made = channel_changes::create(guild_id, &wanted, REASON).await?;

    let mut row = ActiveModel {
        guild_id: Set(data_server(db, guild_id).await),
        ..Default::default()
    };
    match purpose {
        Purpose::Recap => row.recap_channel_id = Set(Some(made.id.clone())),
        Purpose::PublicJournal => row.modlog_channel_id = Set(Some(made.id.clone())),
    }
    let saved = create_or_change(db, row, &[Column::GuildId]).await?;
    let action = "Mise à jour de la transparence de la modération";
    tell_changed(engine, member, action).await;
    Ok((made.id, saved))
}
