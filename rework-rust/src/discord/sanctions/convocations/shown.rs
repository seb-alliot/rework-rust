//! What a convocation shows: its message, the first one of its thread, and the buttons the
//! moderators answer a time with.
// Bot: convocationService.ts and convocationRules.ts.
use runique::{prelude::tracing, translation::Lang};

use super::{ACKNOWLEDGED, CLOSED, EXPIRED, buttons::PREFIX, text};
use base_discord::{
    requests::messages::{
        Embed, Mentions, Message,
        components::{Button, Component, Style},
        edit,
    },
    server_content::server,
};
use base_discord_people::identities::{account_avatar, usual_avatar};
use base_writing::format::iso_date;
use entities_team::convocation::Model;

const RED: u32 = 0xed_4245;
const YELLOW: u32 = 0xfe_e75c;
const DARK: u32 = 0x2b_2d31;
const PICTURE: u16 = 128;

/// The message that summons the member, and notifies them.
pub async fn message(summoned: &Model, lang: Lang) -> Message {
    let user_id = summoned.user_id.as_str();
    let account = server::ask_user(user_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, user_id, "photo d'un membre convoqué non lue");
        None
    });
    let picture = account.and_then(|account| account_avatar(&account, PICTURE));
    let picture = picture.unwrap_or_else(|| usual_avatar(user_id));
    Message {
        content: Some(format!("<@{user_id}>")),
        ..Message::embed(embed(summoned, picture, lang))
    }
    .notifying(Mentions::of_member(user_id))
}

fn embed(summoned: &Model, picture: String, lang: Lang) -> Embed {
    let user_id = summoned.user_id.as_str();
    let deadline = summoned.deadline.and_utc().timestamp();
    let field = |name: &str, value: String, is_beside: bool| {
        (text(lang, &format!("field_{name}"), &[]), value, is_beside)
    };
    let steps = [
        text(lang, "step_1", &[]),
        text(lang, "step_2", &[("emoji", ACKNOWLEDGED)]),
        text(lang, "step_3", &[]),
    ];
    let is_over = matches!(summoned.status.as_str(), CLOSED | EXPIRED);
    Embed {
        title: text(lang, "embed_title", &[]),
        description: Some(text(lang, "embed_description", &[("user", user_id)])),
        color: if is_over { DARK } else { RED },
        fields: vec![
            field("member", format!("<@{user_id}>"), true),
            field("by", format!("<@{}>", summoned.staff_id), true),
            field(
                "deadline",
                format!("<t:{deadline}:F> (<t:{deadline}:R>)"),
                true,
            ),
            field("reason", summoned.reason.clone(), false),
            field("steps", steps.join("\n"), false),
            field("ack", acknowledgement(summoned, lang), false),
        ],
        footer: what_comes_next(summoned, lang),
        thumbnail: Some(picture),
        timestamp: iso_date(&summoned.created_at),
        ..Embed::default()
    }
}

fn acknowledgement(summoned: &Model, lang: Lang) -> String {
    let status = summoned.status.as_str();
    match summoned.acknowledged_at {
        _ if status == CLOSED => text(lang, "ack_closed", &[]),
        Some(at) => {
            let time = at.and_utc().timestamp().to_string();
            text(lang, "ack_received", &[("time", &time)])
        }
        None if status == EXPIRED => text(lang, "ack_expired", &[]),
        None => text(lang, "ack_pending", &[]),
    }
}

/// What happens without an answer; `None` when nothing does.
fn what_comes_next(summoned: &Model, lang: Lang) -> Option<String> {
    let consequence = match summoned.expiry_action.as_str() {
        "ALERT" => "expiry_alert",
        "WARN" => "expiry_warn",
        "TIMEOUT" => "expiry_timeout",
        _ => return None,
    };
    let consequence = text(lang, consequence, &[]);
    let seconds = (summoned.deadline - summoned.created_at).num_seconds();
    // To the nearest hour.
    let hours = ((seconds + 1800) / 3600).to_string();
    let values = [
        ("hours", hours.as_str()),
        ("consequence", consequence.as_str()),
    ];
    Some(text(lang, "expiry_notice", &values))
}

/// The first message of the thread, with what the member and the staff can do. `guild_id`:
/// the server it is on.
pub fn thread_intro(summoned: &Model, guild_id: &str, lang: Lang) -> Message {
    let user_id = summoned.user_id.as_str();
    let waiting_id = summoned.waiting_channel_id.as_deref();
    let waiting = match waiting_id {
        Some(_) => text(lang, "intro_waiting", &[]),
        None => String::new(),
    };
    let lines = [
        text(lang, "intro_line_1", &[("user", user_id)]),
        String::new(),
        text(lang, "intro_line_2", &[]),
        String::new(),
        text(lang, "intro_line_3", &[]),
        text(lang, "intro_line_4", &[("waiting", &waiting)]),
    ];
    let button =
        |style: Style, action: &str, emoji: &str| button(summoned, style, action, emoji, lang);
    let mut for_member = vec![
        button(Style::Primary, "propose", "🗓️"),
        button(Style::Success, "now", "⚡"),
    ];
    if let Some(waiting_id) = waiting_id {
        let url = format!("https://discord.com/channels/{guild_id}/{waiting_id}");
        let label = text(lang, "button_waiting", &[]);
        for_member.push(Button::link(url, label).with_emoji("🔊"));
    }
    let for_staff = vec![button(Style::Secondary, "close", "🔒")];

    let intro = Embed {
        title: text(lang, "intro_title", &[]),
        description: Some(lines.join("\n")),
        color: YELLOW,
        ..Embed::default()
    };
    Message {
        content: Some(format!("<@{user_id}>")),
        ..Message::embed(intro)
    }
    .with_components(vec![
        Component::buttons(for_member),
        Component::buttons(for_staff),
    ])
    .notifying(Mentions::of_member(user_id))
}

/// Tells the moderator what the member answers, for the staff to accept or not.
pub fn answer_to_weigh(summoned: &Model, said: String, lang: Lang) -> Message {
    let button =
        |style: Style, action: &str, emoji: &str| button(summoned, style, action, emoji, lang);
    Message::text(said)
        .with_components(vec![Component::buttons(vec![
            button(Style::Success, "accept", ACKNOWLEDGED),
            button(Style::Danger, "refuse", "❌"),
        ])])
        .notifying(Mentions::of_member(&summoned.staff_id))
}

fn button(summoned: &Model, style: Style, action: &str, emoji: &str, lang: Lang) -> Button {
    let label = text(lang, &format!("button_{action}"), &[]);
    let custom_id = format!("{PREFIX}{action}:{}", summoned.id);
    Button::new(style, custom_id, label).with_emoji(emoji)
}

/// Writes the message again as the convocation now is, without notifying anybody.
pub async fn refresh(summoned: &Model, lang: Lang) {
    let Some(message_id) = &summoned.message_id else {
        return;
    };
    let message = message(summoned, lang).await.notifying(Mentions::Closed);
    if let Err(error) = edit(&summoned.channel_id, message_id, &message).await {
        tracing::warn!(%error, convocation = summoned.id, "message non mis à jour");
    }
}
