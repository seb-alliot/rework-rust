//! The filters the bot plays itself on every message, one after the other: the first that
//! finds something removes the message and ends there.
// Bot: autoModService.ts, `handleAutoMod`.
pub mod exemptions;
mod hate_symbols;
pub mod posted;
mod sanction;
pub mod settings;
pub mod short_memory;
mod slowdown;
mod spam;

pub use slowdown::lift_overdue;

use runique::prelude::{LazyLock, Regex, tokio};
use twilight_model::gateway::event::Event;

use self::posted::Posted;
use crate::{
    discord_filters::{
        masks::{Kind, Span},
        reposts::{self, Attached, Repost},
    },
    emoji_bans,
};
use base_discord::rights::permissions::MENTION_EVERYONE;
use discord_shared::{failures::Failed, module::Heard};
use entities_protection::auto_mod_config::Model as Filters;
use guild_automod::rule_simulation::matching::{EVERYONE, INVITATION, capitals, emojis};
use guild_moderation::bot_texts::said;

/// A whole invitation, without the sentence around it.
static INVITATION_LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\S*(?:discord\.(?:gg|io|me|li)/|discord(?:app)?\.com/invite/)\S*")
        .expect("the pattern is valid")
});

pub async fn on_message(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if message.author.bot || message.member.is_none() {
        return Ok(());
    }
    let engine = &heard.engine;
    let (filters, bans) = tokio::try_join!(
        settings::filters_of(&engine.db, guild_id),
        emoji_bans::rules_of(&engine.db, guild_id),
    )?;
    if bans.is_empty() && !settings::is_any_on(&filters) {
        return Ok(());
    }
    let Some(author) = posted::author_of(message) else {
        return Ok(());
    };
    let channel_id = message.channel_id.to_string();
    let server = exemptions::server_with(guild_id, &channel_id).await?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    if exemptions::is_exempt(server, &channel_id, &author, &filters) {
        return Ok(());
    }
    let posted = Posted {
        engine,
        guild_id,
        server,
        message,
        author: &author,
        channel_id: &channel_id,
    };

    if filters.preventive_slowmode_enabled {
        slowdown::prevent(&posted, &filters).await;
    }
    if is_spam(&posted, &filters) {
        posted.remove().await;
        if filters.spam_group_slowmode_enabled && slowdown::calm_group(&posted, &filters).await {
            return Ok(());
        }
        return sanction(&posted, &filters.spam_action, "y2_am_spam", &[]).await;
    }
    if has_refused_invitation(&posted, &filters) {
        if filters.links_action == "CENSOR" {
            censor(&posted).await;
            return Ok(());
        }
        let action = &filters.links_action;
        return refuse(&posted, action, "y2_am_invite_share_reason", &[]).await;
    }
    if let Some(percent) = excess_of_capitals(&posted, &filters) {
        let percent = format!("{percent:.0}");
        return refuse(&posted, "WARN", "y2_am_caps", &[("percent", &percent)]).await;
    }
    if let Some(symbol) = hate_symbol(&posted, &filters) {
        let action = &filters.hate_symbols_action;
        return refuse(&posted, action, "y2_am_hate_symbol", &[("symbol", symbol)]).await;
    }
    if emoji_bans::refuse(&posted, &bans).await {
        return Ok(());
    }
    if filters.emojis_enabled {
        let count = emojis(&message.content);
        if is_over(count, filters.emojis_limit) {
            let count = count.to_string();
            return refuse(&posted, "WARN", "y2_am_emojis", &[("count", &count)]).await;
        }
    }
    if filters.mentions_enabled {
        let count = mentions(&posted);
        if is_over(count, filters.mentions_limit) {
            let count = count.to_string();
            return refuse(&posted, "TIMEOUT", "y2_am_mentions", &[("count", &count)]).await;
        }
    }
    if filters.anti_everyone_enabled && names_everyone(&posted) {
        let action = match filters.anti_everyone_action.as_str() {
            "" => "DELETE_AND_WARN",
            action => action,
        };
        return refuse(&posted, action, "y2_am_everyone", &[]).await;
    }
    Ok(())
}

fn is_over(count: usize, most: i32) -> bool {
    count > usize::try_from(most).unwrap_or(0)
}

fn is_spam(posted: &Posted<'_>, filters: &Filters) -> bool {
    let (most, seconds) = (filters.spam_limit, filters.spam_interval_seconds);
    filters.spam_enabled && spam::is_too_fast(posted.guild_id, posted.author.id(), most, seconds)
}

fn has_refused_invitation(posted: &Posted<'_>, filters: &Filters) -> bool {
    let content = posted.message.content.as_str();
    let allowed = filters.links_whitelist.as_deref().unwrap_or_default();
    filters.links_enabled
        && INVITATION.is_match(content)
        && !allowed.iter().any(|site| content.contains(site.as_str()))
}

fn excess_of_capitals(posted: &Posted<'_>, filters: &Filters) -> Option<f64> {
    let least = usize::try_from(filters.caps_min_length).unwrap_or(0);
    let is_on = filters.caps_enabled;
    let percent = is_on.then(|| capitals(&posted.message.content, least))??;
    // Halves go up, as in the texts the bot has always written.
    (percent >= f64::from(filters.caps_threshold_percent)).then(|| percent.round())
}

fn hate_symbol(posted: &Posted<'_>, filters: &Filters) -> Option<&'static str> {
    let allowed = filters.hate_symbols_allowed.as_deref().unwrap_or_default();
    let is_on = filters.hate_symbols_enabled;
    is_on.then(|| hate_symbols::found_in(&posted.message.content, allowed))?
}

/// The members and the roles mentioned, each once.
pub fn mentions(posted: &Posted<'_>) -> usize {
    let mut users: Vec<_> = posted.message.mentions.iter().map(|user| user.id).collect();
    let mut roles = posted.message.mention_roles.clone();
    users.sort_unstable();
    users.dedup();
    roles.sort_unstable();
    roles.dedup();
    users.len() + roles.len()
}

/// Whether the author tried to notify everyone, without the right to.
fn names_everyone(posted: &Posted<'_>) -> bool {
    let is_named = posted.message.mention_everyone || EVERYONE.is_match(&posted.message.content);
    is_named
        && !posted
            .server
            .allows(posted.channel_id, posted.author, MENTION_EVERYONE)
}

/// Removes the message, then sanctions its author for the text `key`.
async fn refuse(
    posted: &Posted<'_>,
    action: &str,
    key: &str,
    values: &[(&str, &str)],
) -> Result<(), Failed> {
    posted.remove().await;
    sanction(posted, action, key, values).await
}

async fn sanction(
    posted: &Posted<'_>,
    action: &str,
    key: &str,
    values: &[(&str, &str)],
) -> Result<(), Failed> {
    let lang = posted.lang().await;
    sanction::give(posted, action, &said(lang, key, values), lang).await
}

/// Posts the message again with its invitations hidden, then removes it: in this order, for
/// its files to still be there. It is removed even when it couldn't be posted again.
async fn censor(posted: &Posted<'_>) {
    let message = posted.message;
    let lang = posted.lang().await;
    posted.announce(&said(lang, "y2_am_invite_share", &[]), "CENSOR");
    let invitations = INVITATION_LINK.find_iter(&message.content);
    let files = message.attachments.iter().map(|file| Attached {
        name: file.filename.clone(),
        url: file.url.clone(),
        size: file.size,
    });
    let repost = Repost {
        guild_id: posted.guild_id.to_string(),
        channel_id: posted.channel_id.to_string(),
        user_id: posted.author.id().to_string(),
        content: message.content.clone(),
        spans: invitations
            .map(|found| Span {
                start: found.start(),
                end: found.end(),
                kind: Kind::Invitation,
            })
            .collect(),
        files: files.collect(),
    };
    reposts::post(posted.engine, &repost).await;
    posted.remove().await;
}
