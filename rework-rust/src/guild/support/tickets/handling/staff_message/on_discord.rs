//! The answer of the staff in the channel of the ticket, under the name they chose.
use runique::prelude::{serde_json::Value, *};

use super::{Author, Sent};
use crate::{
    cycle::{
        NotDone,
        finding::home_of,
        said,
        staff_work::ready_texts::{Place, filled},
    },
    records::journal,
    setup::{settings::TicketSettings, signature, ticket_types},
};
use base_database::{db::now, server_part::ServerPart};
use base_discord::{
    DiscordError, Refusal,
    requests::{
        messages::{self, Mentions, Message},
        webhooks::{self, Appearance, WebhookKey},
    },
    server_content::server::{self, Member},
};
use base_discord_people::identities::{account_avatar, any_avatar_of};
use base_writing::{
    format::IsoDate,
    sent_values::{cut_text, length},
};
use entities_support::ticket::Model;
use guild_core::access::InGuild;

const LONGEST_ON_DISCORD: usize = 2000;

const WEBHOOK: &str = "Kotbo · tickets";
const BOT: &str = "Kotbo";

/// The size of the pictures, as the bot's library asks them.
const PICTURE: u16 = 128;

/// The name of a team the staff answers under.
pub struct Profile {
    name: String,
    avatar_url: Option<String>,
}

// Bot: tickets.ts, `replyProfileList`.
pub async fn profile(db: &ADb, guild_id: &str, id: &str) -> Result<Option<Profile>, DbErr> {
    let Some(settings) = TicketSettings::of_server(db, guild_id).await? else {
        return Ok(None);
    };
    let kept = settings.ticket_reply_profiles.unwrap_or_default();
    let profiles = ticket_types::profiles(&kept);
    let mut profiles = profiles.as_array().into_iter().flatten();
    let chosen = profiles.find(|profile| profile["id"].as_str() == Some(id));
    let written = |profile: &Value, name: &str| profile[name].as_str().map(str::to_string);
    Ok(chosen.map(|profile| Profile {
        name: written(profile, "name").unwrap_or_default(),
        avatar_url: written(profile, "avatarUrl"),
    }))
}

/// What the staff answers.
pub struct Answer<'a> {
    pub content: &'a str,
    pub place: &'a Place<'a>,
    /// The channel of the thread it goes to, when it is one: the webhooks are the channel's.
    pub parent_id: Option<&'a str>,
    /// The team they answer for.
    pub profile: Option<Profile>,
    /// Whom the text may mention.
    pub notified: Mentions,
}

/// Posts as the member, or as the team they answer for, with their signature; as the
/// bot when they chose so, or when no webhook takes it.
pub async fn as_staff(
    engine: &AEngine,
    ticket: &Model,
    staff: &Member,
    answer: Answer<'_>,
) -> Result<Sent, NotDone> {
    let Answer {
        content,
        place,
        parent_id,
        profile,
        notified,
    } = answer;
    let (signed, is_sent_as_me) =
        signature::of_member(&engine.db, &ticket.guild_id, staff.id()).await?;
    let signed = (!signed.is_empty() && profile.is_none())
        .then(|| filled(&signed, ticket, &format!("<@{}>", staff.id()), place));

    let own_picture = any_avatar_of(place.guild_id, staff, PICTURE);
    let shown = match &profile {
        Some(team) => Some((team.name.as_str(), team.avatar_url.as_deref())),
        None => is_sent_as_me.then(|| (staff.shown_name(), Some(own_picture.as_str()))),
    };
    let webhook = match shown {
        Some(_) => webhook_of(engine, ticket, parent_id.unwrap_or(place.channel_id)).await,
        None => None,
    };
    let thread_id = parent_id.map(|_| place.channel_id);
    let mut message_id = None;
    for part in with_signature(content, signed) {
        let part = Message::text(part).notifying(notified.clone());
        let sent = match (&webhook, shown) {
            (Some(key), Some(shown)) => under_name(key, &part, shown, thread_id).await,
            _ => None,
        };
        let sent = match sent {
            Some(sent) => sent,
            None => messages::post(place.channel_id, &part).await?,
        };
        message_id.get_or_insert(sent);
    }

    let (username, display_name) = match &profile {
        Some(team) => (team.name.clone(), team.name.clone()),
        None => (staff.user.username.clone(), staff.shown_name().to_string()),
    };
    Ok(Sent {
        id: message_id.unwrap_or_default(),
        author: Author {
            id: staff.id().to_string(),
            username,
            display_name,
            avatar: profile
                .and_then(|team| team.avatar_url)
                .unwrap_or(own_picture),
            bot: false,
        },
        content: content.to_string(),
        created_at: IsoDate(now()),
    })
}

/// The signature goes under the text, or after it when both don't fit in a message.
fn with_signature(content: &str, signed: Option<String>) -> Vec<String> {
    let Some(signed) = signed else {
        return vec![content.to_string()];
    };
    let joined = format!("{content}\n\n{signed}");
    if length(&joined) <= LONGEST_ON_DISCORD {
        vec![joined]
    } else {
        vec![content.to_string(), signed]
    }
}

/// A webhook of the bot in the channel, whatever its name; made when there is none.
async fn webhook_of(engine: &AEngine, ticket: &Model, channel_id: &str) -> Option<WebhookKey> {
    let found = webhooks::made_by_bot(channel_id).await;
    let known = found.inspect_err(log_webhook).ok()?;
    if let Some(key) = known.iter().find_map(webhooks::Webhook::key) {
        return Some(key);
    }
    let lang = journal::spoken(engine, home_of(ticket)).await;
    let reason = said(&lang, "y3_ticket_webhook_reason");
    let made = webhooks::create(channel_id, WEBHOOK, &reason).await;
    made.inspect_err(log_webhook).ok()?.key()
}

fn log_webhook(error: &DiscordError) {
    tracing::warn!(%error, "webhook des tickets indisponible, le bot répond lui-même");
}

/// `None` when Discord refuses the name, or the webhook is gone.
async fn under_name(
    webhook: &WebhookKey,
    message: &Message,
    (name, avatar_url): (&str, Option<&str>),
    thread_id: Option<&str>,
) -> Option<String> {
    let shown = Appearance {
        name: Some(name),
        avatar_url,
        thread_id,
        keeps_embeds: true,
        ..Appearance::default()
    };
    let sent = webhooks::send(webhook, message, shown).await;
    let sent = sent.inspect_err(|why: &Refusal| {
        tracing::warn!(why = why.in_full(), "réponse non envoyée au nom du staff");
    });
    Some(sent.ok()?.id)
}

/// An administrator of the bot who isn't on the server: the bot posts, and names them.
pub(super) async fn as_bot(
    member: &InGuild,
    channel_id: &str,
    is_for_team: bool,
    content: &str,
) -> Result<Sent, NotDone> {
    let content = if is_for_team {
        content.to_string()
    } else {
        format!("**{}** · {content}", member.session.username)
    };
    let content = cut_text(&content, LONGEST_ON_DISCORD);
    let message = Message::text(content).notifying(Mentions::Closed);
    let id = messages::post(channel_id, &message).await?;
    let bot_id = server::bot_id().await?;
    let bot = server::ask_user(&bot_id).await?;
    let avatar = bot.and_then(|bot| account_avatar(&bot, PICTURE));
    Ok(Sent {
        id,
        author: Author {
            id: bot_id,
            username: BOT.to_string(),
            display_name: BOT.to_string(),
            avatar: avatar.unwrap_or_default(),
            bot: true,
        },
        content: content.to_string(),
        created_at: IsoDate(now()),
    })
}
