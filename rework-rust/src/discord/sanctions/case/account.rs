//! The account of the member, in their case.
// Bot: memberCaseService.ts, `buildIdentityContainer`.
use base_discord::requests::messages::components::Component;

use super::{
    Section,
    frame::{foot, head, identifier},
    read::Case,
};

const COLOR: u32 = 0x8e_cae6;

/// The flags Discord shows on a profile, by their bit, in its own order.
const FLAGS: [(u32, &str); 13] = [
    (0, "🛠️"),
    (1, "🎫"),
    (2, "🎉"),
    (3, "🐛"),
    (6, "🦁"),
    (7, "🧠"),
    (8, "⚖️"),
    (9, "🌟"),
    (14, "🐞"),
    (16, "✅"),
    (17, "👨‍💻"),
    (18, "🛡️"),
    (22, "💻"),
];

pub fn drawn(case: &Case) -> Component {
    let (ink, profile) = (&case.ink, case.profile.as_ref());
    let unknown = || ink.say("y4_memberCase_unknown_f", &[]);
    let line = |emoji: &str, text: &str, value: &str| {
        let text = ink.say(text, &[("value", value)]);
        format!("{} {text}", ink.icon(emoji))
    };
    let locale = profile.and_then(|profile| profile.locale.clone());
    let color = profile.and_then(|profile| profile.accent_color);
    let color = color.map_or_else(unknown, |color| format!("#{color:06x}"));
    let is_bot = case.is_bot() || case.account.as_ref().is_some_and(|account| account.bot);
    let is_bot = if is_bot {
        "y4_memberCase_yes_bot"
    } else {
        "y4_memberCase_no"
    };
    let lines = [
        line("profile", "y4_memberCase_tag_full", &case.tag()),
        line("dot", "y4_memberCase_username", &case.username()),
        line("dot", "y4_memberCase_global_name", &case.global_name()),
        line("dot", "y4_memberCase_server_nick", &case.shown_name()),
        line(
            "dot",
            "y4_memberCase_locale_line",
            &locale.unwrap_or_else(unknown),
        ),
        line("dot", "y4_memberCase_bot_account", &ink.say(is_bot, &[])),
        line("dot", "y4_memberCase_accent", &color),
        line("dot", "y4_memberCase_flags_plain", &flags(case)),
    ];

    let mut parts = head(case, Section::Account, false);
    parts.push(Component::text(lines.join("\n")));
    if let Some(banner) = case.banner() {
        parts.push(Component::separator(true));
        parts.push(Component::gallery([banner]));
    }
    parts.push(Component::separator(true));
    parts.push(identifier(case));
    parts.extend(foot(case, Section::Account));
    Component::container(Some(COLOR), parts)
}

pub fn flags(case: &Case) -> String {
    let worn = case
        .account
        .as_ref()
        .map_or(0, |account| account.public_flags);
    let worn = FLAGS.iter().filter(|(bit, _)| worn & (1_u64 << bit) != 0);
    let mut worn: Vec<&str> = worn.map(|(_, emoji)| *emoji).collect();
    if case.is_bot() {
        worn.push("🤖");
    }
    if worn.is_empty() {
        case.ink.say("y4_memberCase_none", &[])
    } else {
        worn.join(" ")
    }
}
