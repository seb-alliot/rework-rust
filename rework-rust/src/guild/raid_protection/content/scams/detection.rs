//! Whether a text is a scam, and what the member is told of it.
// Bot: phishingFeedService.ts, `detectScam`, `detectKnownScam`, `reasonForScamDetection`.
use runique::{prelude::*, translation::Lang};

use super::{
    addresses::{ascii_of, hosts_in},
    domains::{OFFICIAL, is_under},
    feeds::{is_listed, is_official},
    known::{is_known_text, known_domains},
    lookalikes, signals,
};
use base_database::data_server::data_server;
use entities_protection::raid_protection_config::Model as Settings;
use guild_moderation::bot_texts::said;

const DOMAINS: [&str; 8] = [
    r"d[il1]sc[o0]rd[a-z0-9-]*\.(?!com|gg)[a-z]{2,}",
    r"discord[a-z0-9-]*(nitro|gift|airdrop|app|steam)[a-z0-9-]*\.",
    r"(nitro|gift)[a-z0-9-]*discord[a-z0-9-]*\.",
    r"ste[a4]m[a-z0-9-]*c[o0]mmun[il1]ty(?!\.com)[a-z0-9-]*\.",
    r"steamc?ommunlty\.",
    r"free[-_]?nitro",
    r"nitro[-_]?(free|gen|drop)",
    r"(airdrop|giveaway)[-_]?(nitro|crypto|eth|btc)",
];
const TEXTS: [&str; 3] = [
    r"@everyone[\s\S]{0,120}(free|gratuit)[\s\S]{0,40}(nitro|steam|skin|robux)",
    r"(free|gratuit)\s+(discord\s+)?nitro[\s\S]{0,80}https?://",
    r"(steam\s+gift|cs2?\s*skins?|trade\s*offer)[\s\S]{0,80}https?://(?!(?:[a-z0-9-]+\.)?steam(?:community|powered)\.com)",
];

/// Some look at what comes next, which the usual engine can't.
type Patterns = Vec<fancy_regex::Regex>;

static DOMAIN_PATTERNS: LazyLock<Patterns> = LazyLock::new(|| ready(&DOMAINS));
static TEXT_PATTERNS: LazyLock<Patterns> = LazyLock::new(|| ready(&TEXTS));

/// The start of a host as it is written, `www.` included.
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i-u)https?://([a-z0-9.-]+)").expect("the pattern of an address is valid")
});

fn ready(patterns: &[&str]) -> Patterns {
    let ready = patterns.iter().map(|pattern| {
        fancy_regex::Regex::new(&format!("(?i){pattern}"))
            .expect("the patterns of the scams are valid")
    });
    ready.collect()
}

fn is_like_one_of(patterns: &Patterns, text: &str) -> bool {
    // An error is a text it gave up on.
    let is_like = |pattern: &fancy_regex::Regex| pattern.is_match(text).unwrap_or(false);
    patterns.iter().any(is_like)
}

/// What gives a scam away.
#[derive(Debug)]
pub enum Sign {
    /// A domain the server refuses.
    RefusedHere,
    /// A domain of the lists of phishing.
    Listed,
    /// A domain with the words of a scam.
    Address,
    /// A domain drawn like the one of a brand.
    Lookalike(&'static str),
    /// A bait beside an address.
    Words,
    FakeGiveaway(Vec<&'static str>),
    FakeJob(Vec<&'static str>),
    /// A domain a trap caught.
    KnownDomain,
    /// The copy of a text a trap caught.
    KnownText,
}

#[derive(Debug)]
pub struct Detected {
    pub sign: Sign,
    /// Where it leads, for those found by their address.
    pub domain: Option<String>,
}

impl Detected {
    fn by(sign: Sign) -> Self {
        Self { sign, domain: None }
    }

    fn at(domain: String, sign: Sign) -> Self {
        let domain = Some(domain);
        Self { sign, domain }
    }

    /// What the member and the staff read.
    pub fn reason(&self, lang: Lang) -> String {
        let domain = self.domain.as_deref().unwrap_or_default();
        let in_brackets = if domain.is_empty() {
            String::new()
        } else {
            format!(" ({domain})")
        };
        match &self.sign {
            Sign::FakeGiveaway(_) => said(lang, "y3_scam_giveaway", &[]),
            Sign::FakeJob(_) => said(lang, "y3_scam_recruitment", &[]),
            Sign::KnownText => said(lang, "y3_scam_known_text", &[]),
            Sign::KnownDomain => said(lang, "y3_scam_known_domain", &[("domain", &in_brackets)]),
            Sign::Listed => said(lang, "y3_scam_feed_domain", &[("domain", domain)]),
            Sign::Lookalike(brand) => {
                let values = [("brand", *brand), ("domain", domain)];
                said(lang, "y3_scam_lookalike", &values)
            }
            Sign::RefusedHere | Sign::Address | Sign::Words => {
                said(lang, "y3_scam_link", &[("domain", &in_brackets)])
            }
        }
    }
}

/// The domains the server lets through or refuses, in lower case.
fn lowered(domains: Option<&[String]>) -> Vec<String> {
    let domains = domains.unwrap_or_default().iter();
    domains.map(|domain| domain.to_lowercase()).collect()
}

/// What in the text alone gives a scam away.
pub fn found_in(text: &str, settings: &Settings) -> Option<Detected> {
    found(text, settings, by_address)
}

/// The same for a text read in a picture, then what the traps caught. Letters are misread
/// just as a scam disguises them: only the domains of the lists count.
pub async fn found_in_picture(
    db: &ADb,
    guild_id: &str,
    text: &str,
    settings: &Settings,
) -> Result<Option<Detected>, DbErr> {
    let direct = found(text, settings, |host| by_list(ascii_name_of(host)?));
    if direct.is_some() {
        return Ok(direct);
    }
    known_in(db, guild_id, text, settings).await
}

fn found(
    text: &str,
    settings: &Settings,
    by_address: impl Fn(&str) -> Option<Detected>,
) -> Option<Detected> {
    let allowed = lowered(settings.scam_filter_whitelist.as_deref());
    let refused = lowered(settings.scam_filter_custom_domains.as_deref());

    let written = ADDRESS
        .captures_iter(text)
        .map(|found| found[1].to_lowercase());
    let mut hosts: Vec<String> = Vec::new();
    for host in written.chain(hosts_in(text)) {
        if !hosts.contains(&host) {
            hosts.push(host);
        }
    }

    for host in &hosts {
        let is_trusted = allowed.iter().any(|domain| is_under(host, domain))
            || OFFICIAL.iter().any(|domain| is_under(host, domain));
        if is_trusted {
            continue;
        }
        if refused.iter().any(|domain| is_under(host, domain)) {
            return Some(Detected::at(host.clone(), Sign::RefusedHere));
        }
        let found = by_address(host);
        if found.is_some() {
            return found;
        }
    }
    if is_like_one_of(&TEXT_PATTERNS, text) {
        return Some(Detected::by(Sign::Words));
    }
    // An address the server knows makes the words around it harmless.
    if hosts.iter().any(|host| allowed.contains(host)) {
        return None;
    }
    let giveaway = signals::of_fake_giveaway(text).map(Sign::FakeGiveaway);
    let sign = giveaway.or_else(|| signals::of_fake_job(text).map(Sign::FakeJob));
    sign.map(Detected::by)
}

/// As the lists write it; `None` for one nobody should be refused for.
fn ascii_name_of(host: &str) -> Option<String> {
    let plain = host.strip_prefix("www.").unwrap_or(host);
    ascii_of(plain.trim_end_matches('.')).filter(|host| !is_official(host))
}

fn by_list(plain: String) -> Option<Detected> {
    is_listed(&plain).then(|| Detected::at(plain, Sign::Listed))
}

fn by_address(host: &str) -> Option<Detected> {
    let plain = ascii_name_of(host);
    let listed = plain.clone().and_then(by_list);
    if listed.is_some() {
        return listed;
    }
    if is_like_one_of(&DOMAIN_PATTERNS, host) {
        return Some(Detected::at(host.to_string(), Sign::Address));
    }
    let plain = plain?;
    let brand = lookalikes::copied_brand(&plain)?;
    Some(Detected::at(plain, Sign::Lookalike(brand)))
}

/// Whether the text leads where a trap already caught somebody, or copies what it caught.
pub async fn known_in(
    db: &ADb,
    guild_id: &str,
    text: &str,
    settings: &Settings,
) -> Result<Option<Detected>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let allowed = lowered(settings.scam_filter_whitelist.as_deref());
    let known = known_domains(db, &data_id, text).await?;
    if let Some(domain) = known.into_iter().find(|domain| !allowed.contains(domain)) {
        return Ok(Some(Detected::at(domain, Sign::KnownDomain)));
    }
    let is_known = is_known_text(db, &data_id, text).await?;
    Ok(is_known.then(|| Detected::by(Sign::KnownText)))
}
