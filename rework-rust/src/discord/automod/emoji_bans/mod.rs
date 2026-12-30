//! The emojis, the stickers and the servers of origin a server refuses, each with its own
//! sanction.
// Bot: emojiBanService.ts, `handleEmojiBan`.
mod auto_sanction;
mod found;
pub mod panel;

use runique::{aliases::ADb, prelude::*};

use self::found::Found;
use crate::message_filters::{posted::Posted, short_memory::ShortMemory};
use base_database::data_server::data_server;
use base_discord::requests::messages::{Mentions, Message};
use entities_protection::emoji_ban_rule::{Entity, Model as Ban};
use guild_automod::formulaires::emoji_ban::SANCTIONS;
use guild_discord_logs::event_channel::publish;
use guild_moderation::{applied_sanctions::by_filter::label, bot_texts::said};

/// The event of the journals.
const EVENT: &str = "automod_emoji";
/// A change made on the dashboard is followed after this long.
const FRESH_FOR: Duration = Duration::from_secs(5);
const MOST_NAMED: usize = 5;

static BANS: LazyLock<ShortMemory<Vec<Ban>>> = LazyLock::new(|| ShortMemory::new(FRESH_FOR));

/// Those of the server, or of its network, the oldest first.
pub async fn rules_of(db: &ADb, guild_id: &str) -> Result<Arc<Vec<Ban>>, DbErr> {
    if let Some(bans) = BANS.recall(guild_id) {
        return Ok(bans);
    }
    let data_id = data_server(db, guild_id).await;
    let bans = search!(Entity => GuildId eq data_id, asc CreatedAt)
        .all(db)
        .await?;
    Ok(BANS.keep(guild_id, bans))
}

/// Removes the message and sanctions its author when it holds something refused; `false`
/// when it doesn't.
pub async fn refuse(posted: &Posted<'_>, bans: &[Ban]) -> bool {
    if bans.is_empty() {
        return false;
    }
    let message = posted.message;
    let found = found::in_message(&message.content, &message.sticker_items, bans).await;
    let Some(ban) = strictest(&found) else {
        return false;
    };
    let known = SANCTIONS.into_iter().find(|known| *known == ban.action);
    let action = known.unwrap_or(auto_sanction::DELETE);
    let mut labels: Vec<&str> = Vec::new();
    for found in &found {
        if labels.len() < MOST_NAMED && !labels.contains(&found.label.as_str()) {
            labels.push(&found.label);
        }
    }
    let labels = labels.join(", ");
    let lang = posted.lang().await;
    posted.remove().await;
    posted.announce(
        &said(lang, "x7_emojiban_rule_name", &[]),
        match action {
            "DELETE" => "DELETE",
            "TIMEOUT" => "TIMEOUT",
            _ => "WARN",
        },
    );

    let (engine, guild_id) = (posted.engine, posted.guild_id);
    let reason = said(lang, "x7_emojiban_reason", &[("labels", &labels)]);
    let chosen = (action, ban.duration_min);
    let given = auto_sanction::apply(engine, guild_id, posted.author, chosen, &reason).await;

    let user_id = posted.author.id();
    let notice = Message::text(said(lang, "x7_emojiban_notice", &[("user", user_id)]));
    let notice = notice.notifying(Mentions::of_member(user_id));
    posted.say_for_a_moment(notice).await;

    let not_applied = if given.is_done {
        String::new()
    } else {
        said(lang, "x7_emojiban_log_not_applied", &[])
    };
    let sanction = label(given.action, ban.duration_min);
    let values = [
        ("user", user_id),
        ("channel", posted.channel_id),
        ("labels", labels.as_str()),
        ("sanction", sanction.as_str()),
        ("notApplied", not_applied.as_str()),
    ];
    let told = Message::text(said(lang, "x7_emojiban_log", &values));
    publish(&engine.db, guild_id, EVENT, None, told).await;
    true
}

/// The heaviest of what was found, the first of two as heavy.
fn strictest<'a>(found: &[Found<'a>]) -> Option<&'a Ban> {
    let weight = |ban: &Ban| SANCTIONS.iter().position(|known| *known == ban.action);
    let bans = found.iter().map(|found| found.ban);
    bans.reduce(|heaviest, ban| {
        if weight(ban) > weight(heaviest) {
            ban
        } else {
            heaviest
        }
    })
}
