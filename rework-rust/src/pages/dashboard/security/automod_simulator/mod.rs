//! `/dashboard/{guild_id}/security/filters/simulator?rule=…`: a rule of the
//! filters played again on the server's past messages (`/automod/simulate`), as
//! `RuleSimulator.svelte`. Its fields start from the saved settings; the bot plays
//! the rule, with the roles of the members it keeps in its memory.
mod report;
mod texts;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use self::report::Report;
use super::{
    answers::{blank, done, from_bot, in_place_of},
    filter_tabs::{FILTERS, filter_page, filter_tabs},
    settings_cards::{Config, is_on, listed, read_sent, whole},
};
use crate::common::response::Failure;
use crate::formulaires::security::{CardSettings, Kind, Setting, Written};
use crate::guild::access::Own;
use crate::guild::automod;
use crate::guild::raid_protection;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::{is_from_htmx, refused, saying, saying_failed},
        measures::PageTab,
        member_visit::{OwnVisit, Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/automod_simulator.html";
/// What is under the tabs of the page: the rule, and its report.
const PARTS: &str = "pages/dashboard/security/_automod_simulator.html";
const REPORT: &str = "pages/dashboard/security/_simulation_report.html";
const TAB: &str = "simulator";
const MODULE: &str = "automod";
/// The field of the free expression.
const PATTERN: &str = "pattern";
/// How many days back a rule may be played.
const DAYS: [&str; 3] = ["1", "7", "30"];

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
    /// `None` until a rule is played.
    report: Option<Report>,
    text: Texts,
}

/// The report alone, under the same names.
#[derive(Serialize)]
struct ShownReport {
    report: Option<Report>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    may_apply: bool,
    kind: &'static str,
    kinds: Vec<KindLink>,
    fields: Vec<SimField>,
    /// Two numbers, side by side.
    paired: bool,
    /// Whether the rule is in service, to compare with.
    has_baseline: bool,
    /// This rule, its fields as saved, where the form is sent.
    address: String,
    /// Where its settings are carried over to the filters.
    apply: String,
    /// Whether the filters have such a rule.
    may_carry: bool,
}

#[derive(Serialize)]
struct KindLink {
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

impl Asked {
    fn kind(&self) -> &'static str {
        KINDS
            .iter()
            .map(|(kind, ..)| *kind)
            .find(|kind| *kind == self.rule)
            .unwrap_or("keywords")
    }
}

impl SimField {
    fn setting(&self) -> Setting {
        let kind = if self.lines {
            Kind::Lines { is_lowercase: true }
        } else if self.name == PATTERN {
            Kind::Text
        } else {
            Kind::Whole {
                min: self.min,
                max: self.max,
            }
        };
        setting(self.name, kind)
    }

    /// Shows what was sent instead of what is saved.
    fn put_back(&mut self, sent: &Config) {
        self.value = match sent.get(self.name) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Number(number)) => number.to_string(),
            Some(Value::Array(_)) => listed(sent, self.name).join("\n"),
            _ => String::new(),
        };
    }
}

fn setting(name: &str, kind: Kind) -> Setting {
    Setting {
        name: name.to_string(),
        kind,
    }
}

pub async fn automod_simulator(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let kind = asked.unwrap_or_default().kind();
    show(&engine, &visit, request, kind, None).await
}

/// `POST /security/filters/simulator?rule=…`: plays the rule as the form holds it.
pub async fn simulate(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let kind = asked.unwrap_or_default().kind();
    let (report, sent) = match play(&visit, &request, kind).await {
        Ok(played) => played,
        Err(why) => return Ok(refused(&request, why, &address_of(&visit, kind)).await),
    };
    if !is_from_htmx(&request.headers) {
        return show(&engine, &visit, request, kind, Some((report, sent))).await;
    }
    let shown = ShownReport {
        report: Some(report),
        text: texts(texts::TEXTS),
    };
    Ok(render_page(request, REPORT, None, "simulator", &shown))
}

/// `POST /security/filters/simulator/settings?rule=…`: writes the settings of the
/// rule in the filters, turned on.
pub async fn apply_rule(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let kind = asked.unwrap_or_default().kind();
    let page = address_of(&visit, kind);
    let answer = match write(&visit, &request, kind).await {
        Ok(answer) => answer,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    // Saved, but Discord doesn't have it.
    let warning = answer.get("syncWarning").and_then(Value::as_str);
    if !is_from_htmx(&request.headers) {
        if let Some(warning) = warning {
            runique::error!(request.notices => warning);
            return Ok(done(&request, None, &page).await);
        }
        return Ok(done(&request, Some("sim_applied"), &page).await);
    }
    let parts = in_place_of(
        "#simulator",
        show(&engine, &visit, request, kind, None).await?,
    );
    Ok(match warning {
        Some(warning) => saying_failed(parts, warning),
        None => saying(parts, &text("sim_applied")),
    })
}

fn address_of(visit: &Visit, kind: &str) -> String {
    format!("{}?rule={kind}", filter_page(visit.guild_id(), TAB))
}

/// What the bot answers to the rule sent, and that rule.
async fn play(visit: &Visit, request: &Page, kind: &str) -> Result<(Report, Config), Failure> {
    let (fields, baseline) = fields_of(visit, kind).await?;
    let mut settings: Vec<_> = fields.iter().map(SimField::setting).collect();
    let days = DAYS.map(String::from).to_vec();
    settings.push(setting("days", Kind::Choice(days, Written::Number)));
    settings.push(setting("compare", Kind::Switch));
    let mut rule = read_sent(request, [], settings).await?;
    let days = rule.remove("days");
    let is_compared = rule.remove("compare") == Some(Value::Bool(true));
    let timezone = request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get("tz"));
    let sent = rule.clone();
    rule.insert("kind".to_string(), kind.into());
    let body = json!({
        "rule": rule,
        "baseline": baseline.filter(|_| is_compared),
        "days": days,
        "tz": timezone,
    });
    let answer = visit
        .send_to_bot(Method::POST, "/automod/simulate", &body)
        .await
        .map_err(from_bot)?;
    let answer = serde_json::from_value(answer).map_err(|why| {
        tracing::error!(%why, "simulation de règle illisible");
        Failure::refused(StatusCode::BAD_GATEWAY, &text("save_failed"))
    })?;
    let report = Report::of(answer, visit.guild_id(), kind == "keywords");
    Ok((report, sent))
}

/// Has the bot save the rule, which it copies to Discord's AutoMod.
async fn write(visit: &Visit, request: &Page, kind: &str) -> Result<Value, Failure> {
    let Some((switch, names)) = saved_under(kind) else {
        return Err(Failure::refused(
            StatusCode::BAD_REQUEST,
            &text("save_failed"),
        ));
    };
    let (fields, _) = fields_of(visit, kind).await?;
    let settings = fields.iter().map(SimField::setting).collect();
    let mut sent = read_sent(request, [], settings).await?;
    let mut body = Config::new();
    body.insert(switch.to_string(), true.into());
    for (name, saved) in names {
        let value = sent.remove(*name).unwrap_or_default();
        body.insert((*saved).to_string(), value);
    }
    visit
        .send_to_bot(Method::PATCH, "/automod", &Value::Object(body))
        .await
        .map_err(from_bot)
}

/// The switch of the rule `kind` in the filters, then each of its fields with the
/// setting it is saved under. `None` for a rule the filters don't have.
fn saved_under(kind: &str) -> Option<(&'static str, &'static [(&'static str, &'static str)])> {
    Some(match kind {
        "spam" => (
            "spamEnabled",
            &[
                ("limit", "spamLimit"),
                ("intervalSeconds", "spamIntervalSeconds"),
            ],
        ),
        "links" => ("linksEnabled", &[("whitelist", "linksWhitelist")]),
        "caps" => (
            "capsEnabled",
            &[
                ("thresholdPercent", "capsThresholdPercent"),
                ("minLength", "capsMinLength"),
            ],
        ),
        "emojis" => ("emojisEnabled", &[("limit", "emojisLimit")]),
        "mentions" => ("mentionsEnabled", &[("limit", "mentionsLimit")]),
        "keywords" => (
            "customWordsEnabled",
            &[
                ("keywords", "customWords"),
                ("allowList", "customWordsAllowList"),
            ],
        ),
        _ => return None,
    })
}

async fn fields_of(visit: &Visit, kind: &str) -> Result<(Vec<SimField>, Option<Value>), Failure> {
    saved_rule(visit, kind).await.ok_or_else(|| {
        let why = text("arx_config_unavailable");
        Failure::refused(StatusCode::BAD_GATEWAY, &why)
    })
}

/// `rule`, with the settings of the server; `None` when they can't be read.
async fn saved_rule(visit: &Visit, kind: &str) -> Option<(Vec<SimField>, Option<Value>)> {
    let (automod, raid) = tokio::join!(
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
    let scam = raid.map(|raid| raid.config).unwrap_or_default();
    Some(rule(kind, &automod?.config, &scam))
}

/// The page, or its parts for htmx. `played`: the report, and the rule it is of.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    kind: &'static str,
    played: Option<(Report, Config)>,
) -> Result<Response, Failure> {
    let (shell, saved) = tokio::join!(
        page_frame::load(engine, &visit.member, FILTERS),
        saved_rule(visit, kind),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let here = filter_page(id, TAB);
    let may_apply = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let (report, sent) = played.unzip();
    let content = saved.map(|(mut fields, baseline)| {
        if let Some(sent) = &sent {
            for field in &mut fields {
                field.put_back(sent);
            }
        }
        Content {
            may_apply,
            kind,
            kinds: KINDS
                .iter()
                .map(|(value, icon, label)| KindLink {
                    label: text(label),
                    icon,
                    href: format!("{here}?rule={value}"),
                    active: *value == kind,
                })
                .collect(),
            paired: fields.len() == 2 && !fields[0].lines,
            fields,
            has_baseline: baseline.is_some(),
            address: format!("{here}?rule={kind}"),
            apply: format!("{here}/settings?rule={kind}"),
            may_carry: saved_under(kind).is_some(),
        }
    });
    let page = SimulatorPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        content,
        report,
        text: texts(texts::TEXTS),
    };
    let form = blank::<CardSettings>(&request, CardSettings::NAME);
    request.context.insert("cards_form", &form);
    let is_parts = is_from_htmx(&request.headers) && page.content.is_some();
    let (template, shell) = if is_parts {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "simulator", &page))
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
                name: PATTERN,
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
