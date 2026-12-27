//! The shortcuts above the list. The bot writes the name of a module as it wants:
//! they know it by its words.
use super::address::Source;

pub const ALL: &str = "all";

/// Those of a source, with their label; the first one keeps everything.
pub fn of(source: Source) -> &'static [(&'static str, &'static str)] {
    match source {
        Source::Staff => &[
            (ALL, "lgj_preset_all"),
            ("sensitive", "lgj_preset_sensitive"),
            ("sanctions", "lgj_preset_sanctions"),
            ("roles", "lgj_preset_roles"),
            ("config", "lgj_preset_config"),
        ],
        Source::Discord => &[
            (ALL, "lgj_preset_all"),
            ("messages", "lgj_preset_messages"),
            ("members", "lgj_preset_members"),
            ("voice", "lgj_preset_voice"),
            ("channels", "lgj_preset_channels"),
        ],
        Source::Changes => &[
            (ALL, "lgj_preset_all"),
            ("messages", "lgj_preset_messages"),
            ("members", "lgj_preset_members"),
            ("roles", "lgj_preset_roles"),
            ("channels", "lgj_preset_channels"),
        ],
        Source::Automod => &[
            (ALL, "lgj_preset_all"),
            ("block", "dam_action_block"),
            ("timeout", "dam_action_timeout"),
            ("alert", "dam_action_alert"),
        ],
    }
}

/// The one asked, everything for one the source doesn't have.
pub fn asked(source: Source, id: &str) -> &'static str {
    of(source)
        .iter()
        .find(|(known, _)| *known == id)
        .map_or(ALL, |(known, _)| known)
}

pub fn label_of(source: Source, id: &str) -> &'static str {
    of(source)
        .iter()
        .find(|(known, _)| *known == id)
        .map_or("lgj_preset_all", |(_, label)| label)
}

const SANCTIONS: [&str; 5] = ["sanction", "modération", "moderation", "ban", "avertis"];
const ROLES: [&str; 4] = ["rôle", "role", "staff", "grade"];
const MEMBERS: [&str; 6] = ["membre", "member", "arriv", "accueil", "rôle", "role"];

/// Whether an entry of `source` is one of the shortcut `id`.
pub fn keeps(source: Source, id: &str, module: &str, event_type: &str, is_sensitive: bool) -> bool {
    let module = module.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| module.contains(word));
    match (source, id) {
        (Source::Staff, "sensitive") => is_sensitive,
        (Source::Staff, "sanctions") => has(&SANCTIONS),
        (Source::Staff, "roles") => has(&ROLES),
        (Source::Staff, "config") => !has(&SANCTIONS) && !has(&ROLES),
        (Source::Discord, "messages") => has(&["message"]),
        (Source::Discord, "members") => has(&MEMBERS),
        (Source::Discord, "voice") => has(&["vocal", "voice"]),
        (Source::Discord, "channels") => has(&["salon", "channel"]),
        (Source::Changes, "messages") => event_type == "MESSAGE_UPDATE",
        (Source::Changes, "members") => event_type == "MEMBER_UPDATE",
        (Source::Changes, "roles") => event_type == "ROLE_UPDATE",
        (Source::Changes, "channels") => event_type.starts_with("CHANNEL"),
        (Source::Automod, "block") => event_type == "BLOCK",
        (Source::Automod, "timeout") => event_type == "TIMEOUT",
        (Source::Automod, "alert") => event_type == "ALERT",
        _ => true,
    }
}
