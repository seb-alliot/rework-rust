//! The bots of a server: which ones Kotbo knows, and what they do there.
mod known_bots;
mod other_bots;
pub mod profiles;
mod traces;

use runique::{prelude::*, translation::t};

use crate::Site;
use base_discord::server_content::server::{User, kind};
use base_discord_people::identities::{IMAGES, usual_avatar};
use base_writing::format::{name_sort_key, without_accents};
use known_bots::KNOWN_BOTS;
use other_bots::OTHER_BOTS;
use profiles::{LevelingProfile, TicketProfile};
use traces::{Place, Trace};

pub struct KnownBot {
    pub key: &'static str,
    pub label: &'static str,
    /// The names of its account.
    usernames: &'static [&'static str],
    covers: &'static [&'static str],
    traces: &'static [&'static Trace],
    pub leveling: Option<&'static LevelingProfile>,
    pub tickets: Option<&'static TicketProfile>,
}

impl KnownBot {
    const NOTHING: Self = Self {
        key: "",
        label: "",
        usernames: &[],
        covers: &[],
        traces: &[],
        leveling: None,
        tickets: None,
    };
}

/// A feature with a trace on the server.
#[derive(Serialize)]
pub struct ActiveFeature {
    pub feature: &'static str,
    pub evidence: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedBot {
    id: String,
    username: String,
    /// `None` for a bot Kotbo doesn't know, as the next one.
    label: Option<&'static str>,
    key: Option<&'static str>,
    avatar_url: String,
    pub covers: &'static [&'static str],
    pub active_features: Vec<ActiveFeature>,
    #[serde(skip)]
    pub known: Option<&'static KnownBot>,
}

/// The bots of the server but Kotbo, those it knows first.
pub fn detected(site: Site<'_>) -> Vec<DetectedBot> {
    let others = site.members.iter().map(|member| &member.user);
    let mut bots: Vec<DetectedBot> = others
        .filter(|user| user.bot && user.id != site.own_id)
        .map(|user| describe(site, user))
        .collect();
    bots.sort_by_cached_key(|bot| (bot.label.is_none(), name_sort_key(&bot.username)));
    bots
}

fn describe(site: Site<'_>, user: &User) -> DetectedBot {
    let named = named(&user.username);
    let known = named.and_then(|named| named.bot);
    DetectedBot {
        id: user.id.clone(),
        username: user.username.clone(),
        label: named.map(|named| named.label),
        key: named.map(|named| named.key),
        avatar_url: match &user.avatar {
            Some(hash) => format!("{IMAGES}/avatars/{}/{hash}.png?size=64", user.id),
            None => usual_avatar(&user.id),
        },
        covers: known.map_or(&[][..], |known| known.covers),
        active_features: known.map_or_else(Vec::new, |known| active_features(site, known)),
        known,
    }
}

/// One trace for each feature: the first found.
fn active_features(site: Site<'_>, bot: &KnownBot) -> Vec<ActiveFeature> {
    let mut found: Vec<ActiveFeature> = Vec::new();
    for trace in bot.traces {
        let is_known = found.iter().any(|known| known.feature == trace.feature);
        if !is_known && is_there(site, trace) {
            found.push(ActiveFeature {
                feature: trace.feature,
                evidence: t(trace.said).into_owned(),
            });
        }
    }
    found
}

fn is_there(site: Site<'_>, trace: &Trace) -> bool {
    let of_channel = match trace.place {
        Place::Role => {
            let mut roles = site.server.roles.iter();
            return roles.any(|role| trace.pattern.is_match(&role.name));
        }
        Place::Channel => kind::TEXT,
        Place::Category => kind::CATEGORY,
    };
    let mut channels = site.server.channels.iter();
    channels.any(|channel| channel.kind == of_channel && trace.pattern.is_match(&channel.name))
}

/// What a name leads to.
#[derive(Clone, Copy)]
struct Named {
    key: &'static str,
    label: &'static str,
    /// `None` when Kotbo does nothing of what it does.
    bot: Option<&'static KnownBot>,
}

/// Each name with and without its spaces: both are written.
static BY_NAME: LazyLock<HashMap<String, Named>> = LazyLock::new(|| {
    let known = KNOWN_BOTS.iter().map(|bot| {
        let named = Named {
            key: bot.key,
            label: bot.label,
            bot: Some(bot),
        };
        (named, bot.usernames)
    });
    let others = OTHER_BOTS.iter().map(|&(key, label, usernames)| {
        let bot = None;
        (Named { key, label, bot }, usernames)
    });
    let mut by_name = HashMap::new();
    for (named, usernames) in known.chain(others) {
        for username in usernames {
            let spaced = plain(username);
            by_name.entry(spaced.replace(' ', "")).or_insert(named);
            by_name.entry(spaced).or_insert(named);
        }
    }
    by_name
});

/// What follows one of them isn't the name: « Ticket Tool | Support ».
const SEPARATORS: [char; 7] = ['|', '•', '·', '/', '»', '–', ':'];

/// The whole name first, then what comes before a separator. A name that only starts
/// like a known one isn't it.
fn named(username: &str) -> Option<Named> {
    let find = |name: &str| {
        let spaced = plain(name);
        let found = BY_NAME.get(&spaced);
        found
            .or_else(|| BY_NAME.get(&spaced.replace(' ', "")))
            .copied()
    };
    find(username).or_else(|| find(username.split(SEPARATORS).next()?))
}

/// The letters and the digits of a name, a space for all the rest: « ProBot ✨ » is
/// « probot ».
fn plain(name: &str) -> String {
    let name = without_accents(name);
    let words = name.split(|letter: char| !letter.is_ascii_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}
