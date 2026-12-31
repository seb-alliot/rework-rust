//! What a sanctioned member leaves behind: the invitations they made, and what they wrote
//! in the last day. The server chooses the sanctions that take them away.
// Bot: sanctionCleanupService.ts.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::messages::{Page, history, remove_many},
    rights::permissions::{MANAGE_MESSAGES, READ_MESSAGE_HISTORY, VIEW_CHANNEL},
    server_content::{
        invitations,
        server::{self, kind},
    },
};
use base_writing::format::created_at_of_id;
use entities_measures::guild_invite;
use entities_protection::raid_protection_config as settings;
use entities_sanctions::sanction::SanctionType;

const WRITTEN_WITHIN: TimeDelta = TimeDelta::hours(24);
/// Only the last hundred messages of each are read.
const MOST_CHANNELS: usize = 60;
const READ_IN_EACH: u8 = 100;

/// How many of each were removed.
#[derive(Default)]
pub struct Removed {
    pub invitations: usize,
    pub messages: usize,
}

/// Cleans up after a sanction of this `kind`. The moderator may ask for the invitations
/// whatever the server chose. Nothing here fails the sanction.
pub async fn after(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    kind: &SanctionType,
    wants_invitations: bool,
) -> Removed {
    let (invitations, messages) = match chosen_for(db, guild_id, kind).await {
        Ok(chosen) => chosen,
        Err(error) => {
            tracing::warn!(%error, guild_id, "réglages du nettoyage non lus");
            (false, false)
        }
    };
    let mut removed = Removed::default();
    if wants_invitations || invitations {
        removed.invitations = remove_invitations(db, guild_id, user_id).await;
    }
    if messages {
        removed.messages = match remove_messages(guild_id, user_id).await {
            Ok(count) => count,
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, "nettoyage incomplet");
                0
            }
        };
    }
    removed
}

/// Whether the server wants the invitations, then the messages, removed.
async fn chosen_for(db: &ADb, guild_id: &str, kind: &SanctionType) -> Result<(bool, bool), DbErr> {
    let chosen = search!(settings::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .columns([
            settings::Column::SanctionCleanupTypes,
            settings::Column::SanctionCleanupInvites,
            settings::Column::SanctionCleanupMessages,
        ])
        .into_tuple::<(Option<Vec<String>>, bool, bool)>()
        .one(db)
        .await?;
    let Some((Some(kinds), invitations, messages)) = chosen else {
        return Ok((false, false));
    };
    let is_cleaned = kinds.iter().any(|chosen| chosen == kind.db_value());
    Ok((is_cleaned && invitations, is_cleaned && messages))
}

async fn remove_invitations(db: &ADb, guild_id: &str, user_id: &str) -> usize {
    const WHY: &str = "Kotbo : nettoyage après sanction";

    let all = match invitations::of_server(guild_id).await {
        Ok(all) => all,
        Err(error) => {
            tracing::warn!(%error, guild_id, "invitations non lues");
            return 0;
        }
    };
    let mut removed = Vec::new();
    for invitation in all {
        let is_theirs = invitation
            .inviter
            .as_ref()
            .is_some_and(|inviter| inviter.id == user_id);
        if is_theirs && invitations::remove(&invitation.code, WHY).await.is_ok() {
            removed.push(invitation.code);
        }
    }
    if removed.is_empty() {
        return 0;
    }
    let noted = guild_invite::Entity::update_many()
        .col_expr(guild_invite::Column::IsDeleted, Expr::value(true))
        .col_expr(guild_invite::Column::UpdatedAt, Expr::value(now()))
        .filter(guild_invite::Column::Code.is_in(removed.iter().map(String::as_str)))
        .exec(db)
        .await;
    if let Err(error) = noted {
        tracing::warn!(%error, guild_id, "invitations supprimées non notées");
    }
    removed.len()
}

async fn remove_messages(guild_id: &str, user_id: &str) -> Result<usize, DiscordError> {
    const NEEDED: u128 = VIEW_CHANNEL | READ_MESSAGE_HISTORY | MANAGE_MESSAGES;

    let bot_id = server::bot_id().await?;
    let server = server::server(guild_id).await?;
    let bot = server::member(guild_id, &bot_id).await?;
    let (Some(server), Some(bot)) = ((*server).as_ref(), (*bot).as_ref()) else {
        return Ok(0);
    };
    let since = now() - WRITTEN_WITHIN;
    let open = server.channels.iter().filter(|channel| {
        matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT | kind::VOICE)
            && server.allows(&channel.id, bot, NEEDED)
    });
    let open: Vec<&str> = open
        .take(MOST_CHANNELS)
        .map(|channel| channel.id.as_str())
        .collect();
    let mut removed = 0;
    for channel_id in open {
        // A channel that can't be read or cleaned doesn't stop the others.
        let Ok(recent) = history(channel_id, READ_IN_EACH, Page::Latest).await else {
            continue;
        };
        let theirs: Vec<&str> = recent
            .iter()
            .filter(|posted| posted.author.id == user_id)
            .map(|posted| posted.id.as_str())
            .filter(|id| created_at_of_id(id).is_some_and(|at| at >= since))
            .collect();
        if !theirs.is_empty() && remove_many(channel_id, &theirs).await.is_ok() {
            removed += theirs.len();
        }
    }
    Ok(removed)
}
