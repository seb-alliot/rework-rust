//! What the staff is told of a message caught, or that would have been.
// Bot: spam/index.ts, `sendAlert`.
use runique::prelude::{LazyLock, Regex, tracing};

use super::Caught;
use base_database::db::now;
use base_discord::requests::messages::{Embed, Message, post};
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use guild_core::staff_server::{self, Alert};
use guild_discord_logs::event_channel::channel_for;
use guild_moderation::bot_texts::said;
use guild_raid_protection::spam::judgement::{Action, Signal};

/// The event of the journals.
const EVENT: &str = "automod_spam";
const BLUE: u32 = 0x5865f2;
const RED: u32 = 0xed4245;
const YELLOW: u32 = 0xfee75c;
const LONGEST_SIGNALS: usize = 1000;
const LONGEST_MESSAGE: usize = 500;

static CUSTOM_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("<a?:[A-Za-z0-9_]{2,32}:[0-9]{17,20}>").expect("the pattern is valid")
});

/// In the channel chosen for the anti-spam, else in the journal of the server; then to the
/// staff's own server, for what was really done.
pub(super) async fn send(caught: &Caught<'_>) {
    let (db, guild_id) = (&caught.posted.engine.db, caught.posted.guild_id);
    let chosen = caught.settings.alert_channel_id.as_deref();
    let channel_id = match channel_for(db, guild_id, EVENT, chosen).await {
        Ok(Some(channel_id)) => channel_id,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(
                ?error,
                guild_id,
                "salon des alertes de l'anti-spam illisible"
            );
            return;
        }
    };
    let embed = embed_of(caught);
    if let Err(error) = post(&channel_id, &Message::embed(embed.clone())).await {
        tracing::warn!(%error, guild_id, channel_id, "alerte de l'anti-spam non postée");
    }
    if !caught.settings.shadow_mode {
        staff_server::tell(db, guild_id, Alert::Moderation, embed).await;
    }
}

fn embed_of(caught: &Caught<'_>) -> Embed {
    let text = |key: &str| said(caught.lang, &format!("x8_spam_{key}"), &[]);
    let (posted, verdict) = (caught.posted, caught.verdict);
    let is_shadow = caught.settings.shadow_mode;
    let (color, title) = match caught.action {
        _ if is_shadow => (BLUE, "alert_title_shadow"),
        Action::TimeOut | Action::Ban => (RED, "alert_title"),
        Action::Log | Action::Delete => (YELLOW, "alert_title"),
    };
    let action = match caught.action {
        Action::Log => "action_log",
        Action::Delete => "action_delete",
        Action::TimeOut => "action_timeout",
        Action::Ban => "action_ban",
    };
    let user_id = posted.author.id();
    let content = match posted.message.content.as_str() {
        "" => text("no_text"),
        content => shortened(content, LONGEST_MESSAGE),
    };
    let fields = [
        ("member", format!("<@{user_id}> (`{user_id}`)"), true),
        ("channel", format!("<#{}>", posted.channel_id), true),
        ("score", format!("**{}**/100", verdict.score), true),
        ("action", text(action), true),
        ("families", verdict.families.len().to_string(), true),
        ("trust", format!("×{:.2}", verdict.trust), true),
        ("signals", listed(&verdict.signals), false),
        ("message", content, false),
    ];
    let fields = fields
        .into_iter()
        .map(|(name, value, is_inline)| (text(&format!("field_{name}")), value, is_inline));
    Embed {
        title: text(title),
        description: is_shadow.then(|| text("alert_shadow_desc")),
        color,
        fields: fields.collect(),
        timestamp: iso_date(&now()),
        ..Embed::default()
    }
}

fn listed(signals: &[Signal]) -> String {
    if signals.is_empty() {
        return "-".to_string();
    }
    let lines = signals.iter().map(|signal| {
        let detail = signal.detail.as_ref();
        let detail = detail.map_or_else(String::new, |detail| format!(" - {detail}"));
        format!("• **{}** ({}){detail}", signal.label, signal.score)
    });
    shortened(&lines.collect::<Vec<_>>().join("\n"), LONGEST_SIGNALS)
}

/// `text`, its end left out past `longest`: never in the middle of an emoji of a server,
/// which would show as plain text.
fn shortened(text: &str, longest: usize) -> String {
    const CUT: &str = "...";

    if length(text) <= longest {
        return text.to_string();
    }
    let end = cut_text(text, longest - CUT.len()).len();
    let mut emojis = CUSTOM_EMOJI.find_iter(text);
    let parted = emojis.find(|emoji| emoji.start() < end && end < emoji.end());
    let end = parted.map_or(end, |emoji| emoji.start());
    format!("{}{CUT}", &text[..end])
}
