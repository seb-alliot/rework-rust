//! `/dashboard/{guild_id}/security/filters/simulator?rule=…`: a rule of the
//! filters played again on the server's past messages (`/automod/simulate`), as
//! `RuleSimulator.svelte`. Its fields start from the saved settings; the bot
//! answers a POST, so `automod_simulator.js` draws the report.
mod texts;

use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use super::{
    filter_tabs::{FILTERS, filter_page, filter_tabs},
    settings_cards::{Config, is_on, listed, whole},
};
use crate::common::response::Failure;
use crate::guild::access::Own;
use crate::guild::automod;
use crate::guild::raid_protection;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/automod_simulator.html";
const TAB: &str = "simulator";
const MODULE: &str = "automod";

/// The rules, with their icon and label.
const KINDS: [(&str, &str, &str); 9] = [
    ("keywords", "type", "sim_kind_keywords"),
    ("links", "link", "sim_kind_links"),
    ("caps", "type", "sim_kind_caps"),
    ("emojis", "smile", "sim_kind_emojis"),
    ("mentions", "at-sign", "sim_kind_mentions"),
    ("everyone", "megaphone", "sim_kind_everyone"),
    ("spam", "clock", "sim_kind_spam"),
    ("scam", "shield-alert", "sim_kind_scam"),
    ("regex", "code", "sim_kind_regex"),
];

/// What the script says of the report; `{…}` is filled there.
const REPORT_TEXTS: [&str; 31] = [
    "sim_allow_here",
    "sim_allowed",
    "sim_approximate",
    "sim_by_day",
    "sim_by_day_desc",
    "sim_coverage",
    "sim_deleted",
    "sim_diff_body",
    "sim_diff_title",
    "sim_fp_prefix",
    "sim_kpi_authors",
    "sim_kpi_exempted",
    "sim_kpi_false_positives",
    "sim_kpi_false_positives_hint",
    "sim_kpi_matched",
    "sim_kpi_per_day",
    "sim_kpi_scanned",
    "sim_kpi_share",
    "sim_no_match",
    "sim_no_match_desc",
    "sim_none",
    "sim_open_discord",
    "sim_samples_desc",
    "sim_samples_title",
    "sim_staff",
    "sim_tab_added",
    "sim_tab_all",
    "sim_tab_removed",
    "sim_top_authors",
    "sim_top_channels",
    "sim_truncated",
];

#[derive(Deserialize, Default)]
pub struct Asked {
    #[serde(default)]
    rule: String,
}

/// `/automod`, `/raid-protection`.
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    config: Config,
}

#[derive(Serialize)]
struct SimulatorPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    may_apply: bool,
    kind: &'static str,
    kinds: Vec<Kind>,
    fields: Vec<SimField>,
    /// Two numbers, side by side.
    paired: bool,
    /// The rule in service, sent to compare with: JSON, or empty when it is off.
    baseline: String,
    /// The address of the same rule, its fields as saved.
    reset: String,
    /// Whether its settings can be carried over to the filters.
    may_carry: bool,
    /// For the script.
    report_texts: String,
}

#[derive(Serialize)]
struct Kind {
    label: String,
    icon: &'static str,
    href: String,
    active: bool,
}

/// `lines`: a list, one item by line.
#[derive(Serialize)]
struct SimField {
    name: &'static str,
    label: String,
    hint: String,
    lines: bool,
    value: String,
    min: i64,
    max: i64,
    placeholder: &'static str,
}

fn number(
    name: &'static str,
    label: &str,
    hint: &str,
    value: Option<i64>,
    (min, max): (i64, i64),
) -> SimField {
    SimField {
        name,
        label: text(label),
        hint: if hint.is_empty() {
            String::new()
        } else {
            text(hint)
        },
        lines: false,
        value: value.map_or_else(String::new, |value| value.to_string()),
        min,
        max,
        placeholder: "",
    }
}

fn lines(
    name: &'static str,
    label: &str,
    hint: &str,
    value: Vec<String>,
    placeholder: &'static str,
) -> SimField {
    SimField {
        name,
        label: text(label),
        hint: if hint.is_empty() {
            String::new()
        } else {
            text(hint)
        },
        lines: true,
        value: value.join("\n"),
        min: 0,
        max: 0,
        placeholder,
    }
}

pub async fn automod_simulator(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Result<Response, Failure> {
    let kind = KINDS
        .iter()
        .map(|(kind, ..)| *kind)
        .find(|kind| *kind == asked.rule)
        .unwrap_or("keywords");
    let (shell, automod, raid) = tokio::join!(
        page_frame::load(&engine, &visit.member, FILTERS),
        read_answer::<Answer>(automod::filters::read(visit.engine(), visit.member.clone())),
        async {
            if kind == "scam" {
                read_answer::<Answer>(raid_protection::settings::read(
                    visit.engine(),
                    Own(visit.member.clone()),
                ))
                .await
            } else {
                None
            }
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let here = filter_page(id, TAB);
    let may_apply = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let content = automod.map(|automod| {
        let saved = automod.config;
        let scam = raid.map(|raid| raid.config).unwrap_or_default();
        let (fields, baseline) = rule(kind, &saved, &scam);
        let report_texts: Map<String, Value> = REPORT_TEXTS
            .iter()
            .map(|name| ((*name).to_string(), Value::String(text(name))))
            .collect();
        Content {
            may_apply,
            kind,
            kinds: KINDS
                .iter()
                .map(|(value, icon, label)| Kind {
                    label: text(label),
                    icon,
                    href: format!("{here}?rule={value}"),
                    active: *value == kind,
                })
                .collect(),
            paired: fields.len() == 2 && !fields[0].lines,
            fields,
            baseline: baseline.map_or_else(String::new, |baseline| baseline.to_string()),
            reset: format!("{here}?rule={kind}"),
            may_carry: !matches!(kind, "regex" | "scam" | "everyone"),
            report_texts: Value::Object(report_texts).to_string(),
        }
    });
    let page = SimulatorPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        content,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "simulator", &page).await)
}

/// The fields of `kind`, as saved, and the rule in service when it is on.
fn rule(kind: &str, saved: &Config, scam: &Config) -> (Vec<SimField>, Option<Value>) {
    let on = |name: &str| is_on(saved, name);
    let value = |name: &str, usual: i64| whole(saved, name).unwrap_or(usual);
    match kind {
        "spam" => (
            vec![
                number("limit", "sim_spam_limit", "", Some(value("spamLimit", 5)), (2, 50)),
                number("intervalSeconds", "sim_spam_interval", "", Some(value("spamIntervalSeconds", 5)), (1, 60)),
            ],
            on("spamEnabled").then(|| {
                json!({ "kind": kind, "limit": value("spamLimit", 5), "intervalSeconds": value("spamIntervalSeconds", 5) })
            }),
        ),
        "links" => (
            vec![lines("whitelist", "sim_links_whitelist", "sim_links_whitelist_hint", listed(saved, "linksWhitelist"), "discord.gg/monserveur")],
            on("linksEnabled").then(|| json!({ "kind": kind, "whitelist": listed(saved, "linksWhitelist") })),
        ),
        "caps" => (
            vec![
                number("thresholdPercent", "sim_caps_threshold", "", Some(value("capsThresholdPercent", 80)), (20, 100)),
                number("minLength", "sim_caps_min_length", "", Some(value("capsMinLength", 10)), (1, 200)),
            ],
            on("capsEnabled").then(|| {
                json!({ "kind": kind, "thresholdPercent": value("capsThresholdPercent", 80), "minLength": value("capsMinLength", 10) })
            }),
        ),
        "emojis" | "mentions" => {
            let (setting, switch, label) = if kind == "emojis" {
                ("emojisLimit", "emojisEnabled", "sim_emojis_limit")
            } else {
                ("mentionsLimit", "mentionsEnabled", "sim_mentions_limit")
            };
            (
                vec![number("limit", label, "sim_limit_hint", Some(value(setting, 5)), (1, 100))],
                on(switch).then(|| json!({ "kind": kind, "limit": value(setting, 5) })),
            )
        }
        "everyone" => (Vec::new(), on("antiEveryoneEnabled").then(|| json!({ "kind": kind }))),
        "regex" => (
            vec![SimField {
                name: "pattern",
                label: text("sim_regex"),
                hint: text("sim_regex_hint"),
                lines: false,
                value: String::new(),
                min: 0,
                max: 300,
                placeholder: r"n[i1]tr[o0]\s*(free|gratuit)",
            }],
            None,
        ),
        "scam" => {
            let whitelist = listed(scam, "scamFilterWhitelist");
            let blocked = listed(scam, "scamFilterCustomDomains");
            (
                vec![
                    lines("whitelist", "sim_scam_whitelist", "sim_scam_whitelist_hint", whitelist.clone(), ""),
                    lines("customDomains", "sim_scam_blocked", "", blocked.clone(), ""),
                ],
                is_on(scam, "scamFilterEnabled")
                    .then(|| json!({ "kind": kind, "whitelist": whitelist, "customDomains": blocked })),
            )
        }
        _ => {
            let words = listed(saved, "customWords");
            let allowed = listed(saved, "customWordsAllowList");
            (
                vec![
                    lines("keywords", "sim_keywords", "sim_keywords_hint", words.clone(), "arnaque\n*nitro*\ngratuit*"),
                    lines("allowList", "sim_allowlist", "sim_allowlist_hint", allowed.clone(), ""),
                ],
                (on("customWordsEnabled") && !words.is_empty())
                    .then(|| json!({ "kind": "keywords", "keywords": words, "allowList": allowed })),
            )
        }
    }
}
