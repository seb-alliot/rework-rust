//! The lists of phishing domains the community around Discord keeps, downloaded now and then.
// Bot: phishingFeedService.ts, `refreshPhishingFeeds`, `checkDomainAgainstFeeds`.
use std::{
    sync::{Mutex, PoisonError, RwLock, RwLockReadGuard},
    time::Instant,
};

use reqwest::Client;
use runique::prelude::{serde_json::Value, *};

use super::{
    addresses::ascii_of,
    domains::{is_harmless, is_under, with_parents},
};

const CONFIRMED: [&str; 2] = [
    "https://raw.githubusercontent.com/Discord-Anti-Scam/scam-links/main/list.json",
    "https://raw.githubusercontent.com/nikolaischunk/discord-phishing-links/main/domain-list.json",
];
const SUSPECT: &str = "https://raw.githubusercontent.com/nikolaischunk/discord-phishing-links/main/suspicious-list.json";

const REFRESHED_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// While no list could be read.
const BEFORE_ASKING_AGAIN: Duration = Duration::from_secs(60);
const PATIENCE: Duration = Duration::from_secs(10);
const LONGEST_HOST: usize = 253;

/// The other domains of the brands the scams copy.
const OFFICIAL_TOO: [&str; 8] = [
    "discord.media",
    "discord.new",
    "discord.co",
    "discordstatus.com",
    "dis.gd",
    "roblox.com",
    "epicgames.com",
    "metamask.io",
];

/// The domains of all the lists. Their suspects are refused as well as the others.
static LISTED: LazyLock<RwLock<HashSet<String>>> = LazyLock::new(RwLock::default);
static ASKED_AT: Mutex<Option<Instant>> = Mutex::new(None);

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .user_agent("Kotbo")
        .timeout(PATIENCE)
        .build()
        .expect("the HTTP client can be built")
});

fn all_listed() -> RwLockReadGuard<'static, HashSet<String>> {
    LISTED.read().unwrap_or_else(PoisonError::into_inner)
}

/// Whether nothing under it is ever a scam.
pub(super) fn is_official(host: &str) -> bool {
    is_harmless(host) || OFFICIAL_TOO.iter().any(|domain| is_under(host, domain))
}

/// Whether `host`, or what it is under, is in a list.
pub(super) fn is_listed(host: &str) -> bool {
    let listed = all_listed();
    with_parents(host).iter().any(|host| listed.contains(*host))
}

/// Downloads the lists again, aside, once they are too old.
pub fn keep_fresh() {
    let has_none = all_listed().is_empty();
    let wait = if has_none {
        BEFORE_ASKING_AGAIN
    } else {
        REFRESHED_EVERY
    };
    let mut asked_at = ASKED_AT.lock().unwrap_or_else(PoisonError::into_inner);
    if asked_at.is_some_and(|at| at.elapsed() < wait) {
        return;
    }
    *asked_at = Some(Instant::now());
    drop(asked_at);
    tokio::spawn(refresh());
}

/// Out of reach, the lists stay as they were.
async fn refresh() {
    let (first, second, suspect) = tokio::join!(
        domains_at(CONFIRMED[0]),
        domains_at(CONFIRMED[1]),
        domains_at(SUSPECT),
    );
    let mut listed: HashSet<String> = first.into_iter().chain(second).collect();
    if listed.is_empty() {
        return;
    }
    listed.extend(suspect);
    let count = listed.len();
    tracing::info!(count, "listes de domaines d'hameçonnage à jour");
    *LISTED.write().unwrap_or_else(PoisonError::into_inner) = listed;
}

/// What a list is sent as: its domains alone, or under their name.
#[derive(Deserialize)]
#[serde(untagged)]
enum Sent {
    Alone(Vec<Value>),
    Named { domains: Vec<Value> },
}

async fn domains_at(address: &str) -> Vec<String> {
    let sent = async {
        let answer = HTTP.get(address).send().await?.error_for_status()?;
        answer.json::<Sent>().await
    };
    let domains = match sent.await {
        Ok(Sent::Alone(domains) | Sent::Named { domains }) => domains,
        Err(error) => {
            tracing::warn!(%error, "liste de domaines d'hameçonnage hors d'atteinte");
            return Vec::new();
        }
    };
    let written = domains.iter().filter_map(Value::as_str);
    written.filter_map(domain_in).collect()
}

/// The domain of a line; `None` for one nobody should be refused for.
fn domain_in(line: &str) -> Option<String> {
    let line = line.trim().to_lowercase();
    let line = line.strip_prefix("https://").unwrap_or(&line);
    let line = line.strip_prefix("http://").unwrap_or(line);
    let host = line.split('/').next().unwrap_or_default();
    let host = match host.rsplit_once(':') {
        Some((host, port)) if port.parse::<u32>().is_ok() => host,
        _ => host,
    };
    let host = host.strip_prefix("www.").unwrap_or(host);
    let host = host.trim_end_matches('.');
    if host.len() > LONGEST_HOST {
        return None;
    }
    let host = ascii_of(host)?;
    let is_spared = is_harmless(&host) || OFFICIAL_TOO.contains(&host.as_str());
    (!is_spared).then_some(host)
}
