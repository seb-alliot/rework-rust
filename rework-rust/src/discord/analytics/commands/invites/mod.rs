//! `/invites`: who brought whom, the invitations of the server, and making one that gives
//! roles or lets in some accounts only.
mod chart;
mod completion;
mod create;
mod durations;
mod info;
mod inviter;
mod overview;
mod standings;

use runique::{chrono::NaiveDateTime, prelude::tracing, translation::Lang};

use base_discord::{DiscordError, Refusal, requests::messages::Message};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::CommandCall};

pub use completion::complete;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        let refusal = Message::text(said(call.lang, "b5_guild_only"));
        return call.answer_privately(&refusal).await;
    };
    match call.path().as_slice() {
        ["create"] => create::create(call, guild_id).await,
        ["info"] => info::info(call, guild_id).await,
        ["overview"] => overview::overview(call, guild_id).await,
        ["stats"] => inviter::stats(call, guild_id).await,
        ["leaderboard"] => standings::leaderboard(call, guild_id).await,
        _ => Ok(()),
    }
}

/// When the invitation ends, as Discord counts down to it.
fn ending(at: Option<NaiveDateTime>, lang: Lang) -> String {
    match at {
        Some(at) => format!("<t:{}:R>", at.and_utc().timestamp()),
        None => said(lang, "inv_never"),
    }
}

fn yes_or_no(is_so: bool, lang: Lang) -> String {
    said(lang, if is_so { "inv_yes" } else { "inv_no" })
}

fn mentions_of(role_ids: &[String]) -> String {
    let mentions: Vec<String> = role_ids.iter().map(|id| format!("<@&{id}>")).collect();
    mentions.join(" ")
}

/// Discord's own number was lost on the way: the status tells enough of it.
fn with_code(error: DiscordError) -> Refusal {
    const UNKNOWN_CHANNEL: u32 = 10003;
    const MISSING_PERMISSIONS: u32 = 50013;

    let code = match error {
        DiscordError::Refused(403) => Some(MISSING_PERMISSIONS),
        DiscordError::Refused(404) => Some(UNKNOWN_CHANNEL),
        _ => None,
    };
    Refusal {
        code,
        ..error.into()
    }
}

/// What to say of `failure`: its cause when it is a known one, else the text `usual`.
fn told_of(call: &CommandCall, failure: &Failed, usual: &str) -> String {
    let unexpected = Failed::Undelivered("").told();
    let told = failure.told();
    if told != unexpected {
        return told.to_string();
    }
    tracing::error!(%failure, "commande /invites en échec");
    said(call.lang, usual)
}
