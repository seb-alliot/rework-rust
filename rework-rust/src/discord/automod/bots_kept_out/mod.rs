//! Where a server wants it, a bot that somebody else than the owner adds is removed at
//! once. The owner may let one in beforehand: [`command`].
// Bot: autoModService.ts, `handleAntiBotAdd`.
mod bypasses;
pub mod command;
mod told;

use runique::{chrono::TimeDelta, prelude::*, sea_orm::DerivePartialModel};
use twilight_model::gateway::event::Event;

use base_discord::{
    DiscordError,
    members::sanctions,
    server_content::{
        audit_log::{self, Entry, Kind},
        server::{self, Server},
    },
};
use discord_shared::{calls::tag_of, failures::Failed, module::Heard};
use entities_protection::auto_mod_config;
use guild_core::language;
use guild_moderation::bot_texts::said;

use crate::refused;
use told::Removed;

/// The event of the journals.
const EVENT: &str = "security_anti_bot";
const BAN: &str = "BAN";
const USUAL_ACTION: &str = "KICK";

const JUST_WRITTEN: TimeDelta = TimeDelta::seconds(10);
const LAST_ENTRIES: u8 = 5;
/// Discord may write its journal a little after the bot is there.
const JOURNAL_IS_LATE: Duration = Duration::from_millis(500);

#[derive(DerivePartialModel)]
#[sea_orm(entity = "auto_mod_config::Entity")]
struct Settings {
    anti_bot_enabled: bool,
    /// `KICK` or `BAN`.
    anti_bot_action: String,
    /// The members who may add bots, besides the owner.
    anti_bot_bypass_users: Option<Vec<String>>,
}

pub async fn on_arrival(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MemberAdd(arrival)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let user = &arrival.user;
    let bot_id = user.id.to_string();
    if !user.bot || bot_id == server::bot_id().await.map_err(refused)? {
        return Ok(());
    }
    let engine = &heard.engine;
    let Some(settings) = settings_of(engine, guild_id).await? else {
        return Ok(());
    };
    let tag = tag_of(user);
    if let Some(by) = bypasses::consume(engine, guild_id, &bot_id).await {
        tracing::info!(guild_id, bot_id, tag, by, "bot admis par /bypass");
        return Ok(());
    }

    let server = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    let added_by = who_added(guild_id, &bot_id).await;
    if added_by
        .as_deref()
        .is_some_and(|id| may_add(server, &settings, id))
    {
        return Ok(());
    }

    let lang = language::spoken_on(&engine.db, guild_id).await;
    let action = match settings.anti_bot_action.as_str() {
        "" => USUAL_ACTION,
        action => action,
    };
    let reason = said(lang, "y2_am_bot_reason", &[]);
    let removal = remove(guild_id, &bot_id, action, &reason).await;
    match &removal {
        Ok(()) => tracing::info!(guild_id, bot_id, tag, ?added_by, action, "bot retiré"),
        Err(error) => tracing::warn!(%error, guild_id, bot_id, tag, action, "bot non retiré"),
    }
    let removed = Removed {
        bot_id: &bot_id,
        tag: &tag,
        action,
        added_by: added_by.as_deref(),
        is_failed: removal.is_err(),
    };
    told::tell(&engine.db, server, lang, removed).await;
    Ok(())
}

/// `None` where bots may come.
async fn settings_of(engine: &AEngine, guild_id: &str) -> Result<Option<Settings>, DbErr> {
    let settings = search!(auto_mod_config::Entity => GuildId eq guild_id)
        .into_select()
        .into_partial_model::<Settings>()
        .one(&engine.db)
        .await?;
    Ok(settings.filter(|settings| settings.anti_bot_enabled))
}

fn may_add(server: &Server, settings: &Settings, user_id: &str) -> bool {
    let mut trusted = settings.anti_bot_bypass_users.iter().flatten();
    server.belongs_to(user_id) || trusted.any(|id| id == user_id)
}

/// The journal of the server says it; `None` when it can't be read, or says nothing.
async fn who_added(guild_id: &str, bot_id: &str) -> Option<String> {
    let is_about =
        |entry: &Entry| entry.is_within(JUST_WRITTEN) && entry.target_id.as_deref() == Some(bot_id);
    for is_last in [false, true] {
        match audit_log::last(guild_id, Kind::BotAdded, LAST_ENTRIES).await {
            Ok(entries) => {
                if let Some(entry) = entries.into_iter().find(is_about) {
                    return entry.user_id;
                }
            }
            Err(error) => {
                tracing::warn!(%error, guild_id, bot_id, "journal d'audit illisible, ajout inconnu");
                return None;
            }
        }
        if !is_last {
            tokio::time::sleep(JOURNAL_IS_LATE).await;
        }
    }
    None
}

async fn remove(
    guild_id: &str,
    bot_id: &str,
    action: &str,
    reason: &str,
) -> Result<(), DiscordError> {
    if action == BAN {
        sanctions::ban(guild_id, bot_id, 0, reason).await
    } else {
        sanctions::kick(guild_id, bot_id, reason).await
    }
}
