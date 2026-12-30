//! The bots that promote servers, and how long each makes wait between two bumps
//! (`BUMP_PROVIDERS` in the TypeScript bot).
use base_writing::format::without_accents;
use runique::chrono::TimeDelta;

pub struct Provider {
    pub key: &'static str,
    pub label: &'static str,
    /// Its names on Discord, as [`plain`] writes them.
    names: &'static [&'static str],
    pub wait: TimeDelta,
    /// The identifier of its `/bump`, which makes it clickable. Only once checked.
    pub command_id: Option<&'static str>,
}

const PROVIDERS: [Provider; 6] = [
    Provider {
        key: "disboard",
        label: "Disboard",
        names: &["disboard", "disboard org"],
        wait: TimeDelta::hours(2),
        command_id: Some("947088344167366698"),
    },
    Provider {
        key: "discadia",
        label: "Discadia",
        names: &["discadia"],
        wait: TimeDelta::hours(4),
        command_id: None,
    },
    Provider {
        key: "dsme",
        label: "DiscordServers.com",
        names: &["discordservers", "dsme", "discordservers com"],
        wait: TimeDelta::hours(6),
        command_id: None,
    },
    Provider {
        key: "disforge",
        label: "Disforge",
        names: &["disforge"],
        wait: TimeDelta::hours(4),
        command_id: None,
    },
    Provider {
        key: "discordl",
        label: "DiscordL.org",
        names: &["dl", "bot dl", "discordl", "discordl org"],
        wait: TimeDelta::hours(2),
        command_id: None,
    },
    Provider {
        key: "frenchgg",
        label: "French.gg",
        names: &["french gg", "frenchgg"],
        wait: TimeDelta::hours(2),
        command_id: None,
    },
];

/// The one whose bot is called `username`.
pub fn called(username: &str) -> Option<&'static Provider> {
    let name = plain(username);
    PROVIDERS
        .iter()
        .find(|provider| provider.names.contains(&name.as_str()))
}

pub fn with_key(key: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|provider| provider.key == key)
}

/// Small letters and digits alone, one space for all the rest.
fn plain(name: &str) -> String {
    let name = without_accents(name);
    let words = name.split(|letter: char| !letter.is_ascii_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}
