//! The fields of each kind of rule as the server saved them, and the rule in service
//! the one tried is compared with.
use runique::prelude::*;

use super::tried_rule::{SimField, expression, lines, number};
use page_settings_cards::{Config, is_on, listed, whole_number_in};

/// A rule that is on, as the bot plays it.
#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub(super) enum InService {
    Spam {
        limit: i64,
        interval_seconds: i64,
    },
    Links {
        whitelist: Vec<String>,
    },
    Caps {
        threshold_percent: i64,
        min_length: i64,
    },
    Emojis {
        limit: i64,
    },
    Mentions {
        limit: i64,
    },
    Everyone,
    Scam {
        whitelist: Vec<String>,
        custom_domains: Vec<String>,
    },
    Keywords {
        keywords: Vec<String>,
        allow_list: Vec<String>,
    },
}

type Saved = (Vec<SimField>, Option<InService>);

/// The fields of `kind`, as saved, and the rule in service when it is on.
pub(super) fn rule(kind: &str, saved: &Config, scam: &Config) -> Saved {
    let on = |name: &str| is_on(saved, name);
    let value = |name: &str| whole_number_in(saved, name).unwrap_or(5);
    match kind {
        "spam" => {
            let (limit, interval_seconds) = (value("spamLimit"), value("spamIntervalSeconds"));
            let fields = vec![
                number("limit", "sim_spam_limit", "", limit, (2, 50)),
                number(
                    "intervalSeconds",
                    "sim_spam_interval",
                    "",
                    interval_seconds,
                    (1, 60),
                ),
            ];
            let rule = on("spamEnabled").then_some(InService::Spam {
                limit,
                interval_seconds,
            });
            (fields, rule)
        }
        "links" => {
            let whitelist = listed(saved, "linksWhitelist");
            let fields = vec![lines(
                "whitelist",
                "sim_links_whitelist",
                "sim_links_whitelist_hint",
                &whitelist,
                "discord.gg/monserveur",
            )];
            let rule = on("linksEnabled").then_some(InService::Links { whitelist });
            (fields, rule)
        }
        "caps" => caps(saved),
        "emojis" => {
            let limit = value("emojisLimit");
            let rule = on("emojisEnabled").then_some(InService::Emojis { limit });
            (vec![most("sim_emojis_limit", limit)], rule)
        }
        "mentions" => {
            let limit = value("mentionsLimit");
            let rule = on("mentionsEnabled").then_some(InService::Mentions { limit });
            (vec![most("sim_mentions_limit", limit)], rule)
        }
        "everyone" => {
            let rule = on("antiEveryoneEnabled").then_some(InService::Everyone);
            (Vec::new(), rule)
        }
        "regex" => (vec![expression()], None),
        "scam" => scams(scam),
        _ => keywords(saved),
    }
}

/// How many of them a message may hold.
fn most(label: &str, limit: i64) -> SimField {
    number("limit", label, "sim_limit_hint", limit, (1, 100))
}

fn caps(saved: &Config) -> Saved {
    let threshold_percent = whole_number_in(saved, "capsThresholdPercent").unwrap_or(80);
    let min_length = whole_number_in(saved, "capsMinLength").unwrap_or(10);
    let fields = vec![
        number(
            "thresholdPercent",
            "sim_caps_threshold",
            "",
            threshold_percent,
            (20, 100),
        ),
        number("minLength", "sim_caps_min_length", "", min_length, (1, 200)),
    ];
    let rule = is_on(saved, "capsEnabled").then_some(InService::Caps {
        threshold_percent,
        min_length,
    });
    (fields, rule)
}

fn scams(saved: &Config) -> Saved {
    let whitelist = listed(saved, "scamFilterWhitelist");
    let custom_domains = listed(saved, "scamFilterCustomDomains");
    let fields = vec![
        lines(
            "whitelist",
            "sim_scam_whitelist",
            "sim_scam_whitelist_hint",
            &whitelist,
            "",
        ),
        lines("customDomains", "sim_scam_blocked", "", &custom_domains, ""),
    ];
    let rule = is_on(saved, "scamFilterEnabled").then_some(InService::Scam {
        whitelist,
        custom_domains,
    });
    (fields, rule)
}

fn keywords(saved: &Config) -> Saved {
    let keywords = listed(saved, "customWords");
    let allow_list = listed(saved, "customWordsAllowList");
    let fields = vec![
        lines(
            "keywords",
            "sim_keywords",
            "sim_keywords_hint",
            &keywords,
            "arnaque\n*nitro*\ngratuit*",
        ),
        lines(
            "allowList",
            "sim_allowlist",
            "sim_allowlist_hint",
            &allow_list,
            "",
        ),
    ];
    let is_in_service = is_on(saved, "customWordsEnabled") && !keywords.is_empty();
    let rule = is_in_service.then_some(InService::Keywords {
        keywords,
        allow_list,
    });
    (fields, rule)
}
