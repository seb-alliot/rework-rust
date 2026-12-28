//! Silencing, kicking and banning a member. Who asks is checked by the caller,
//! with `rights::reach::outranks`; the bot's own rights are checked here.
use reqwest::Method;
use runique::prelude::{NaiveDateTime, Serialize};

use super::{allowed, bans, path_of, present};
use crate::{
    DiscordError,
    requests::api::{change, remove},
    rights::{permissions::BAN_MEMBERS, reach::BotReach},
    server_content::server,
};
use base_writing::format::iso_date;

/// Silences the member until this date, twenty-eight days ahead at the most;
/// `None` lets them speak again.
pub async fn time_out(
    guild_id: &str,
    user_id: &str,
    until: Option<NaiveDateTime>,
    reason: &str,
) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct Silence {
        communication_disabled_until: Option<String>,
    }

    let path = path_of(guild_id, user_id)?;
    let target = present(guild_id, user_id).await?;
    allowed(BotReach::on(guild_id).await?.may_time_out(&target))?;
    let silence = Silence {
        communication_disabled_until: until.as_ref().map(iso_date),
    };
    change(Method::PATCH, &path, &silence, reason).await?;
    Ok(())
}

pub async fn kick(guild_id: &str, user_id: &str, reason: &str) -> Result<(), DiscordError> {
    let path = path_of(guild_id, user_id)?;
    let target = present(guild_id, user_id).await?;
    allowed(BotReach::on(guild_id).await?.may_kick(&target))?;
    remove(&path, reason).await
}

/// Bans an account, on the server or not, and removes what it wrote in the last
/// `erased_seconds`, seven days at the most.
pub async fn ban(
    guild_id: &str,
    user_id: &str,
    erased_seconds: u32,
    reason: &str,
) -> Result<(), DiscordError> {
    const SEVEN_DAYS: u32 = 7 * 24 * 3600;

    #[derive(Serialize)]
    struct Ban {
        delete_message_seconds: u32,
    }

    let path = bans::path_of(guild_id, user_id)?;
    let reach = BotReach::on(guild_id).await?;
    allowed(match server::ask_member(guild_id, user_id).await? {
        Some(target) => reach.may_ban(&target),
        None => reach.has(BAN_MEMBERS),
    })?;
    let ban = Ban {
        delete_message_seconds: erased_seconds.min(SEVEN_DAYS),
    };
    change(Method::PUT, &path, &ban, reason).await?;
    Ok(())
}

/// Lifts a ban; Discord refuses (404) when there is none.
pub async fn unban(guild_id: &str, user_id: &str, reason: &str) -> Result<(), DiscordError> {
    let path = bans::path_of(guild_id, user_id)?;
    allowed(BotReach::on(guild_id).await?.has(BAN_MEMBERS))?;
    remove(&path, reason).await
}
