//! The six rules about messages, from the filters of the server.
use super::written::{Content, Named, OnDiscord};
use base_discord::server_content::automod_rules::{Action, Trigger, Watched};
use base_writing::sent_values::length;
use entities_protection::auto_mod_config::Model as Filters;
use guild_moderation::bot_texts::said;

pub const SPAM: Named = Named {
    name: "Kotbo AutoMod - Spam",
    trigger: Trigger::Spam,
};
pub const MENTIONS: Named = Named {
    name: "Kotbo AutoMod - Mentions",
    trigger: Trigger::MentionSpam,
};
pub const LINKS: Named = Named {
    name: "Kotbo AutoMod - Liens",
    trigger: Trigger::Keyword,
};
pub const WORDS: Named = Named {
    name: "Kotbo AutoMod - Mots personnalisés",
    trigger: Trigger::Keyword,
};
pub const PROFANITY: Named = Named {
    name: "Kotbo AutoMod - Profanités",
    trigger: Trigger::KeywordPreset,
};
pub const INVITATIONS: Named = Named {
    name: "Kotbo AutoMod - Invitations",
    trigger: Trigger::Keyword,
};

pub const INVITATION_LINKS: [&str; 3] = [
    "*discord.gg/*",
    "*discord.com/invite/*",
    "*discordapp.com/invite/*",
];
pub const ALL_LINKS: [&str; 2] = ["*http://*", "*https://*"];
/// Let through where only the links that lead out of Discord are refused.
pub const HARMLESS_LINKS: [&str; 8] = [
    "*discord.com/channels/*",
    "*discordapp.com/channels/*",
    "*discord.com/events/*",
    "*cdn.discordapp.com*",
    "*media.discordapp.net*",
    "*tenor.com*",
    "*giphy.com*",
    "*klipy.com*",
];

/// What Discord takes in a rule.
const MOST_WORDS: usize = 1000;
const LONGEST_WORD: usize = 60;
pub const MOST_ALLOWED: usize = 100;

const USUAL_MENTIONS: i32 = 5;
const USUAL_TIMEOUT: i32 = 60;
/// In seconds; four weeks at most.
const SHORTEST_TIMEOUT: i32 = 5;
const LONGEST_TIMEOUT: i32 = 2_419_200;

/// Writes the rules of the filters that are on, one after the other, and takes away the
/// others.
pub async fn copy(discord: &OnDiscord, filters: &Filters) {
    let wanted = [
        (SPAM, spam(discord, filters)),
        (MENTIONS, mentions(discord, filters)),
        (LINKS, links(discord, filters)),
        (WORDS, words(discord, filters)),
        (PROFANITY, profanity(discord, filters)),
        (INVITATIONS, invitations(discord, filters)),
    ];
    let roles = discord.known_roles(filters.bypass_roles.as_deref());
    let channels = discord.known_channels(filters.bypass_channels.as_deref());
    for (named, content) in wanted {
        match content {
            Some(content) => {
                let (roles, channels) = (roles.clone(), channels.clone());
                discord.put(named, content, roles, channels).await;
            }
            None => discord.remove(named.name).await,
        }
    }
}

fn spam(discord: &OnDiscord, filters: &Filters) -> Option<Content> {
    filters.spam_enabled.then(|| Content {
        watched: Watched::default(),
        actions: blocking(discord, "y2_am_block_spam"),
    })
}

fn mentions(discord: &OnDiscord, filters: &Filters) -> Option<Content> {
    let most = or_usual(filters.mentions_limit, USUAL_MENTIONS).clamp(1, 50);
    filters.mentions_enabled.then(|| Content {
        watched: Watched {
            most_mentions: u8::try_from(most).ok(),
            ..Watched::default()
        },
        actions: blocking(discord, "y2_am_block_mentions"),
    })
}

fn links(discord: &OnDiscord, filters: &Filters) -> Option<Content> {
    if !filters.links_enabled {
        return None;
    }
    // 0: the invitations alone; 1: what leads out of Discord too; 2: every link.
    let level = filters.links_level;
    let refused = INVITATION_LINKS[..2]
        .iter()
        .chain(ALL_LINKS.iter().filter(|_| level != 0));
    let harmless = HARMLESS_LINKS.iter().filter(|_| level == 1);
    let own = filters.links_whitelist.iter().flatten();
    let allowed = harmless
        .map(ToString::to_string)
        .chain(own.map(|site| format!("*{site}*")));
    let text = if filters.links_action == "CENSOR" {
        CENSORED
    } else {
        "y2_am_block_link"
    };
    Some(Content {
        watched: Watched {
            words: Some(refused.map(ToString::to_string).collect()),
            allowed: allowed_list(allowed),
            ..Watched::default()
        },
        actions: blocking(discord, text),
    })
}

fn words(discord: &OnDiscord, filters: &Filters) -> Option<Content> {
    if !filters.custom_words_enabled {
        return None;
    }
    let words = refused_words(filters.custom_words.iter().flatten());
    let (action, seconds) = (
        &filters.custom_words_action,
        filters.custom_words_timeout_sec,
    );
    (!words.is_empty()).then(|| Content {
        watched: Watched {
            words: Some(words),
            allowed: allowed_words(filters.custom_words_allow_list.as_deref()),
            ..Watched::default()
        },
        actions: chosen(discord, action, seconds, "y2_am_block_word"),
    })
}

fn profanity(discord: &OnDiscord, filters: &Filters) -> Option<Content> {
    let lists = [
        (filters.profanity_preset_profanity, 1),
        (filters.profanity_preset_sexual, 2),
        (filters.profanity_preset_slurs, 3),
    ];
    let lists = lists.into_iter().filter(|(is_on, _)| *is_on);
    let lists: Vec<u8> = lists.map(|(_, list)| list).collect();
    let (action, seconds) = (&filters.profanity_action, filters.profanity_timeout_sec);
    (filters.profanity_enabled && !lists.is_empty()).then(|| Content {
        watched: Watched {
            lists: Some(lists),
            allowed: allowed_words(filters.profanity_allow_list.as_deref()),
            ..Watched::default()
        },
        actions: chosen(discord, action, seconds, "y2_am_block_profanity"),
    })
}

fn invitations(discord: &OnDiscord, filters: &Filters) -> Option<Content> {
    let servers = filters.invite_filter_allowed_guilds.iter().flatten();
    let servers = servers
        .map(|code| code.trim())
        .filter(|code| !code.is_empty());
    let allowed = servers.map(|code| format!("*discord.gg/{code}*"));
    let (action, seconds) = (
        &filters.invite_filter_action,
        filters.invite_filter_timeout_sec,
    );
    filters.invite_filter_enabled.then(|| Content {
        watched: Watched {
            words: Some(INVITATION_LINKS.map(str::to_string).to_vec()),
            allowed: allowed_list(allowed),
            ..Watched::default()
        },
        actions: chosen(discord, action, seconds, "y2_am_block_invite"),
    })
}

/// The bot posts the message again, without what is refused.
const CENSORED: &str = "y2_am_censor_block";

/// Holds the message back, telling its author the text `key`, then tells the staff.
fn blocking(discord: &OnDiscord, key: &str) -> Vec<Action> {
    let told = Some(said(discord.lang, key, &[]));
    let block = Action::Block { told };
    std::iter::once(block).chain(discord.alert()).collect()
}

/// What the server chose: `BLOCK`, `TIMEOUT`, `CENSOR` or `ALERT`. A rule can't do
/// nothing: without a channel for the alert, the message is held back.
fn chosen(discord: &OnDiscord, action: &str, seconds: i32, key: &str) -> Vec<Action> {
    let mut actions = match action {
        "CENSOR" => blocking(discord, CENSORED),
        "BLOCK" | "TIMEOUT" => blocking(discord, key),
        _ => match discord.alert() {
            Some(alert) => vec![alert],
            None => blocking(discord, key),
        },
    };
    if action == "TIMEOUT" {
        let seconds = or_usual(seconds, USUAL_TIMEOUT).clamp(SHORTEST_TIMEOUT, LONGEST_TIMEOUT);
        let seconds = seconds.unsigned_abs();
        actions.insert(1, Action::TimeOut { seconds });
    }
    actions
}

fn or_usual(number: i32, usual: i32) -> i32 {
    if number == 0 { usual } else { number }
}

/// In lower case, without those Discord refuses.
pub fn refused_words<'a>(words: impl Iterator<Item = &'a String>) -> Vec<String> {
    words
        .map(|word| word.trim().to_lowercase())
        .filter(|word| (1..=LONGEST_WORD).contains(&length(word)))
        .take(MOST_WORDS)
        .collect()
}

pub fn allowed_words(words: Option<&[String]>) -> Option<Vec<String>> {
    let words = words.unwrap_or_default().iter();
    let words = words.map(|word| word.trim().to_lowercase());
    allowed_list(words.filter(|word| !word.is_empty()))
}

fn allowed_list(allowed: impl Iterator<Item = String>) -> Option<Vec<String>> {
    let allowed: Vec<String> = allowed.take(MOST_ALLOWED).collect();
    (!allowed.is_empty()).then_some(allowed)
}
