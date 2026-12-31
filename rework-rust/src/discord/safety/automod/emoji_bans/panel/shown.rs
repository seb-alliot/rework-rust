//! What the panel shows at each step.
use runique::translation::Lang;

use super::{SANCTION_MENU, sessions::Session};
use base_discord::requests::messages::{
    Message,
    components::Component,
    menus::{Asked, Choice, Menu},
};
use discord_shared::screens::panels::{DANGER, PRIMARY, SUCCESS};
use entities_protection::emoji_ban_rule::Model as Ban;
use guild_moderation::{applied_sanctions::by_filter::label, bot_texts::said};

/// The sanctions proposed: what the menu sends, the action, how long in minutes, and the
/// end of the name of its text.
pub const PRESETS: [(&str, &str, Option<i32>, &str); 9] = [
    ("DELETE", "DELETE", None, "delete"),
    ("WARN", "WARN", None, "warn"),
    ("TIMEOUT:10", "TIMEOUT", Some(10), "timeout_10m"),
    ("TIMEOUT:60", "TIMEOUT", Some(60), "timeout_1h"),
    ("TIMEOUT:1440", "TIMEOUT", Some(1440), "timeout_1d"),
    ("JAIL", "JAIL", None, "jail"),
    ("KICK", "KICK", None, "kick"),
    ("SOFTBAN", "SOFTBAN", None, "softban"),
    ("BAN", "BAN", None, "ban"),
];
/// Leaves the element allowed.
const SKIP: &str = "SKIP";

pub fn text(lang: Lang, key: &str, values: &[(&str, &str)]) -> String {
    said(lang, &format!("x7_emojiban_{key}"), values)
}

pub fn preset_label(lang: Lang, name: &str) -> String {
    text(lang, &format!("preset_{name}"), &[])
}

fn panel(color: u32, title: &str, parts: Vec<Component>) -> Message {
    let title = Component::text(format!("### {title}"));
    let parts = std::iter::once(title).chain(parts).collect();
    Message::components(vec![Component::container(Some(color), parts)])
}

pub fn refusal(lang: Lang, key: &str) -> Message {
    let title = text(lang, "error_title", &[]);
    let why = Component::text(text(lang, key, &[]));
    panel(DANGER, &title, vec![why])
}

/// Asks for the sanction of the element at `place`. `known` is the rule it has already.
pub fn sanction_step(
    session: &Session,
    token: &str,
    place: usize,
    known: Option<&Ban>,
) -> Option<Message> {
    let lang = session.lang();
    let item = session.items.get(place)?;
    let mut parts = vec![Component::text(item.display.as_str())];
    if let Some(known) = known {
        let sanction = label(&known.action, known.duration_min);
        let already = text(lang, "already", &[("sanction", &sanction)]);
        parts.push(Component::text(already));
    }
    let presets = PRESETS
        .iter()
        .map(|(value, _, _, name)| choice(preset_label(lang, name), value));
    let skip = choice(text(lang, "skip", &[]), SKIP);
    let asked = Asked::one(
        format!("{SANCTION_MENU}{token}"),
        text(lang, "sanction_placeholder", &[]),
    );
    let choices = presets.chain([skip]).collect();
    let done = session.results.len();
    let (index, total) = (
        (done + 1).to_string(),
        (done + session.queue.len()).to_string(),
    );
    let values = [("index", index.as_str()), ("total", total.as_str())];
    parts.extend([
        Component::separator(true),
        Component::menu(Menu::of_choices(asked, choices)),
        Component::text(text(lang, "progress", &values)),
    ]);
    Some(panel(PRIMARY, &text(lang, "sanction_title", &[]), parts))
}

pub fn summary(session: &Session) -> Message {
    let lang = session.lang();
    let results = match session.results.join("\n") {
        none if none.is_empty() => text(lang, "summary_none", &[]),
        results => results,
    };
    let hint = text(lang, "summary_hint", &[]);
    let parts = vec![Component::text(results), Component::text(hint)];
    panel(SUCCESS, &text(lang, "summary_title", &[]), parts)
}

fn choice(label: String, value: &str) -> Choice {
    Choice {
        label,
        value: value.to_string(),
        ..Choice::default()
    }
}
