//! `POST /regulation/publish`: posts the rules in their channel, or writes over the
//! messages already there, and tells the staff.
// Bot: regulationService.ts, `publishOrUpdateRegulationMessage`.
mod pages;
mod staff_notice;

use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
    sea_orm::DerivePartialModel,
    translation::t,
};

use super::article_changes::{enter, record_write};
use crate::bot_texts::{filled, said};
use base_database::{data_server::data_server_of, db::now, server_part::ServerPart};
use base_discord::{
    requests::messages::{
        self, Embed, Message,
        components::{Button, Component, Style},
    },
    rights::bot_access::{NoAccess, open_to_bot},
    server_content::{
        channels::{self, Found},
        server,
    },
};
use base_web::response::Failure;
use entities_servers::{guild, guild_regulation_article as article};
use guild_core::{
    access::{InGuild, Own},
    language,
    provisioning::UnderWay,
    save,
};
use pages::{Shown, drawn};
use staff_notice::Notice;

/// Where the rules go, and where they already are.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Place {
    config_channel_id: Option<String>,
    regulation_channel_id: Option<String>,
    regulation_message_id: Option<String>,
    regulation_message_ids: Option<Vec<String>>,
    regulation_verification_enabled: bool,
    staff_announcement_channel_id: Option<String>,
}

pub struct Published {
    /// Whether at least one of the messages was already there.
    pub is_update: bool,
    /// In the order they are read.
    pub message_ids: Vec<String>,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let published = publish(&engine, &member).await?;
    let mode = if published.is_update {
        "updated"
    } else {
        "created"
    };
    let answer = json!({
        "ok": true,
        "mode": mode,
        "messageId": published.message_ids.first(),
        "messageIds": published.message_ids,
    });
    Ok(Json(answer).into_response())
}

/// Publishes the rules for `member`, who must be allowed to.
pub async fn publish(engine: &AEngine, member: &InGuild) -> Result<Published, Failure> {
    let data_id = enter(&engine.db, member, |rights| rights.can_configure).await?;
    let published = write_once(engine, &member.guild_id, &data_id).await?;
    let (action, done) = if published.is_update {
        ("Actualisation règlement", "mis à jour")
    } else {
        ("Publication règlement", "publié")
    };
    let count = published.message_ids.len();
    let details = format!("Règlement {done} dans le salon de publication ({count} message(s)).");
    record_write(engine, member, action, &details).await;
    Ok(published)
}

/// Publishes the rules again for the bot itself, which spoke another language.
pub async fn write(engine: &AEngine, guild_id: &str) -> Result<Published, Failure> {
    let data_id = data_server_of(&engine.db, guild_id, article::Entity).await;
    write_once(engine, guild_id, &data_id).await
}

async fn write_once(engine: &AEngine, guild_id: &str, data_id: &str) -> Result<Published, Failure> {
    // Two clicks at once would post the rules twice.
    let turn = UnderWay::start(&format!("regulation:{guild_id}"));
    if turn.is_none() {
        return Err(Failure::wrong("api.regulation_being_published"));
    }
    post_all(&engine.db, guild_id, data_id)
        .await
        .map_err(|failure| match failure {
            Failure::Discord(error) => {
                tracing::warn!(%error, guild_id, "règlement non publié");
                Failure::wrong("api.regulation_not_published")
            }
            other => other,
        })
}

async fn post_all(db: &ADb, guild_id: &str, data_id: &str) -> Result<Published, Failure> {
    let place = Place::of_server(db, guild_id).await?;
    let not_chosen = || Failure::wrong("api.regulation_channel_not_chosen");
    let place = place.ok_or_else(not_chosen)?;
    let chosen = [&place.regulation_channel_id, &place.config_channel_id];
    let chosen = chosen.into_iter().flatten().next().ok_or_else(not_chosen)?;
    let lang = language::spoken_on(db, guild_id).await;

    // Of this server only: the rules are a free text.
    let channel = channels::to_write_in(guild_id, chosen).await?;
    let channel = channel.ok_or_else(|| Failure::wrong("api.regulation_channel_out_of_reach"))?;
    let reason = said(lang, "y6_regulation_publish_reason", &[]);
    match open_to_bot(guild_id, &channel, &reason).await {
        Ok(()) => {}
        Err(NoAccess::MayNotOpen) => {
            let why = t("bot.x11_channelaccess_no_manage_roles");
            return Err(Failure::wrong_saying(&filled(
                &why,
                &[("name", &channel.name)],
            )));
        }
        Err(NoAccess::Discord(error)) => return Err(error.into()),
    }

    let articles = search!(article::Entity => GuildId eq data_id, asc SortOrder, asc CreatedAt)
        .all(db)
        .await?;
    let active: Vec<Shown<'_>> = articles
        .iter()
        .filter(|article| article.enabled)
        .map(|article| Shown {
            title: &article.title,
            description: &article.description,
            emoji: article.emoji.as_deref(),
        })
        .collect();
    let known = server::server(guild_id).await?;
    let name = (*known).as_ref().map_or_else(
        || said(lang, "y6_regulation_server_fallback", &[("id", guild_id)]),
        |server| server.name.clone(),
    );
    let embeds = drawn(lang, &name, &active, now().and_utc().timestamp());

    let accept = place.regulation_verification_enabled.then(|| {
        let label = said(lang, "panel_regulation_accept_button", &[]);
        let button = Button::new(Style::Success, "regulation_accept", label).with_emoji("✅");
        Component::buttons(vec![button])
    });
    let previous = already_posted(&place);
    let published = write_all(db, guild_id, &channel, embeds, accept, &previous).await?;
    if let Some(staff_channel) = place.staff_announcement_channel_id.as_deref() {
        let notice = Notice {
            guild_id,
            channel_id: &channel.id,
            message_id: published.message_ids.first().map(String::as_str),
            is_update: published.is_update,
            active: active.len(),
            total: articles.len(),
            lang,
        };
        staff_notice::tell(staff_channel, notice).await;
    }
    Ok(published)
}

/// The messages of the rules; a server that published before they could be several has
/// one only.
fn already_posted(place: &Place) -> Vec<String> {
    let several = place.regulation_message_ids.clone().unwrap_or_default();
    if several.is_empty() {
        place.regulation_message_id.iter().cloned().collect()
    } else {
        several
    }
}

/// Writes each page over the message in its place, or posts it, then removes the
/// messages of pages that are no more. What was posted is kept even when the rest
/// fails: the next try writes over it.
async fn write_all(
    db: &ADb,
    guild_id: &str,
    channel: &Found,
    embeds: Vec<Embed>,
    accept: Option<Component>,
    previous: &[String],
) -> Result<Published, Failure> {
    let total = embeds.len();
    let mut accept = accept;
    let mut message_ids = Vec::with_capacity(total);
    let mut is_update = false;
    let mut failed = None;
    for (place, embed) in embeds.into_iter().enumerate() {
        // The button goes on the last message only.
        let button = if place + 1 == total {
            accept.take()
        } else {
            None
        };
        let message = Message::embed(embed).with_components(button.into_iter().collect());
        let there = previous.get(place).map(String::as_str);
        match messages::edit_or_post(&channel.id, there, &message).await {
            Ok(id) => {
                is_update |= there == Some(id.as_str());
                message_ids.push(id);
            }
            Err(error) => {
                failed = Some(error);
                break;
            }
        }
    }
    let kept = match failed {
        None => message_ids.clone(),
        // Those after the failure are still as they were.
        Some(_) => {
            let left = previous.iter().skip(message_ids.len()).cloned();
            message_ids.iter().cloned().chain(left).collect()
        }
    };
    let changes = guild::ActiveModel {
        regulation_message_id: Set(kept.first().cloned()),
        regulation_message_ids: Set(Some(kept)),
        ..Default::default()
    };
    save(db, guild_id, changes).await?;
    if let Some(error) = failed {
        return Err(error.into());
    }

    for stale in previous.iter().skip(total) {
        if let Err(error) = messages::remove(&channel.id, stale, "").await {
            tracing::warn!(%error, guild_id, stale, "ancien message du règlement non retiré");
        }
    }
    Ok(Published {
        is_update,
        message_ids,
    })
}
