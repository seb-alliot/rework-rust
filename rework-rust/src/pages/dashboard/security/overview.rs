//! `/dashboard/{guild_id}/security`: the audit of the server, its score and
//! what it found, as `SecurityAudit.svelte`. The filters are those of the
//! address: `?severity=`, `?category=`, `?resolved=1`; its fixes send them too.
use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success, warning,
};

use super::answers::from_bot;
use crate::common::response::Failure;
use crate::guild::access::Own;
use crate::guild::raid_protection::security_audit;
use crate::pages::dashboard::shared::route_answers::{query_in, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::{check_action, is_from_htmx, leaving_for, refused, saying, saying_partly},
        member_visit::{OwnVisit, Visit, render_page},
        page_links::{link_to, query_of},
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/overview.html";
/// All it shows, for htmx.
const PARTS: &str = "pages/dashboard/security/_overview.html";
const PATH: &str = "/security";
const MODULE: &str = "raid_protection";
/// The circumference of the score's ring, its radius being 52.
const RING: f64 = 2.0 * std::f64::consts::PI * 52.0;

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_close",
    "common_retry",
    "mp_module_off_title",
    "nav_modules",
    "sax_all",
    "sax_admins",
    "sax_apply",
    "sax_bots",
    "sax_bulk_desc",
    "sax_bulk_title",
    "sax_by_category",
    "sax_by_category_desc",
    "sax_confirmation",
    "sax_degraded",
    "sax_degraded_desc",
    "sax_desc",
    "sax_empty_filter",
    "sax_empty_filter_desc",
    "sax_enable_all",
    "sax_findings",
    "sax_members",
    "common_refresh",
    "sax_risky_desc",
    "sax_show_all",
    "sax_show_resolved",
    "sax_stat_critical",
    "sax_stat_info",
    "sax_stat_ok",
    "sax_stat_warning",
    "sax_title",
    "sax_unavailable",
    "sax_webhooks",
];

/// `/raid-protection/audit`.
#[derive(Deserialize)]
struct Answer {
    report: Option<Report>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    score: i64,
    grade: String,
    categories: Vec<CategoryScore>,
    findings: Vec<Finding>,
    #[serde(default)]
    degraded: Vec<String>,
    stats: Stats,
    generated_at: DateTime<Utc>,
    duration_ms: i64,
}

#[derive(Deserialize)]
struct CategoryScore {
    category: String,
    label: String,
    score: i64,
    counts: Counts,
}

#[derive(Deserialize)]
struct Counts {
    critical: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    member_count: i64,
    admin_member_count: i64,
    bot_count: i64,
    webhook_count: Option<i64>,
}

#[derive(Deserialize)]
struct Finding {
    id: String,
    category: String,
    severity: String,
    title: String,
    detail: String,
    recommendation: Option<String>,
    #[serde(default)]
    weight: i64,
    #[serde(default)]
    entities: Vec<Entity>,
    fix: Option<Fix>,
    link: Option<FindingLink>,
}

#[derive(Deserialize)]
struct Entity {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
    detail: Option<String>,
}

#[derive(Deserialize)]
struct Fix {
    label: String,
    #[serde(default)]
    risky: bool,
}

#[derive(Deserialize)]
struct FindingLink {
    href: String,
    label: String,
}

/// What the address asks, or what a fix sent.
#[derive(Default, Deserialize, Serialize)]
pub struct Asked {
    severity: Option<String>,
    category: Option<String>,
    resolved: Option<String>,
}

impl Asked {
    fn sent(request: &Page) -> Self {
        let sent = |name: &str| {
            let sent = request.prisme.checked_data()?.get(name)?;
            (!sent.is_empty()).then(|| sent.clone())
        };
        Self {
            severity: sent("severity"),
            category: sent("category"),
            resolved: sent("resolved"),
        }
    }

    fn address(&self, guild_id: &str) -> String {
        address(
            guild_id,
            self.severity.as_deref(),
            self.category.as_deref(),
            self.resolved.as_deref() == Some("1"),
        )
    }
}

/// The page, filtered.
fn address(
    guild_id: &str,
    severity: Option<&str>,
    category: Option<&str>,
    shows_resolved: bool,
) -> String {
    let query = query_of(&[
        ("severity", severity.unwrap_or_default()),
        ("category", category.unwrap_or_default()),
        ("resolved", if shows_resolved { "1" } else { "" }),
    ]);
    link_to(guild_id, &format!("{PATH}{query}"))
}

#[derive(Serialize)]
struct OverviewPage {
    is_off: bool,
    modules: String,
    /// The page, where its fixes are sent.
    here: String,
    asked: Asked,
    /// `None` when the bot doesn't answer.
    shown: Option<Shown>,
    text: Texts,
}

#[derive(Serialize)]
struct Shown {
    score: i64,
    /// `ok`, `fair`, `poor` or `bad`: its colour.
    score_tone: &'static str,
    grade: String,
    ring: String,
    ring_offset: String,
    counts: [i64; 4],
    safe_fixes: Vec<SafeFix>,
    safe_summary: String,
    bulk_run: String,
    bulk_risky: Option<String>,
    risky: Option<String>,
    done_in: String,
    categories: Vec<CategoryRow>,
    stats: [String; 4],
    degraded: Vec<String>,
    findings_desc: String,
    severities: Vec<Pill>,
    /// The category picked, to take it off.
    category: Option<Pill>,
    resolved: Pill,
    findings: Vec<FindingTile>,
    reset: String,
}

#[derive(Serialize)]
struct SafeFix {
    title: String,
    label: String,
    icon: &'static str,
    tone: &'static str,
    weight: i64,
}

#[derive(Serialize)]
struct CategoryRow {
    label: String,
    score: i64,
    tone: &'static str,
    icon: &'static str,
    href: String,
    is_on: bool,
    critical: i64,
}

#[derive(Serialize)]
struct Pill {
    label: String,
    href: String,
    is_on: bool,
    icon: &'static str,
    tone: &'static str,
}

#[derive(Serialize)]
struct FindingTile {
    title: String,
    tone: &'static str,
    icon: &'static str,
    is_wide: bool,
    weight: i64,
    category: String,
    /// The detail, its `**bold**` and its `` `code` `` read: `text`, `strong`
    /// or `code`, then the words.
    detail: Vec<(&'static str, String)>,
    entities: Vec<EntityChip>,
    more: i64,
    recommendation: Option<String>,
    fix: Option<FixButton>,
    link: Option<(String, String)>,
}

#[derive(Serialize)]
struct EntityChip {
    name: String,
    title: String,
}

#[derive(Serialize)]
struct FixButton {
    label: String,
    /// The finding it fixes.
    id: String,
    confirms: Option<String>,
}

/// Its label, icon, tone; the entities a tile lists; whether it is wide.
fn severity(name: &str) -> (&'static str, &'static str, &'static str, usize, bool) {
    match name {
        "CRITICAL" => ("sax_sev_critical", "alert-octagon", "bad", 12, true),
        "WARNING" => ("sax_sev_warning", "alert-triangle", "warn", 6, false),
        "INFO" => ("sax_sev_info", "info", "info", 6, false),
        _ => ("sax_sev_ok", "shield-check", "ok", 0, false),
    }
}

fn category_icon(category: &str) -> &'static str {
    match category {
        "DISCORD" => "message-circle",
        "PERMISSIONS" => "lock",
        "BOTS" => "bot",
        "WEBHOOKS" => "link",
        "INVITES" => "mail-open",
        "MODULES" => "settings",
        "BOT_PERMS" => "shield-alert",
        _ => "sparkles",
    }
}

fn score_tone(score: i64) -> &'static str {
    match score {
        85.. => "ok",
        65.. => "fair",
        45.. => "poor",
        _ => "bad",
    }
}

pub async fn overview(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}

/// `POST /security/fixes/one`: fixes the finding `findingId`. The bot changes the
/// server on Discord, as it does for all of them.
pub async fn fix_finding(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = request.prisme.checked_data();
    let body = json!({ "findingId": sent.and_then(|sent| sent.get("findingId")) });
    let fixed = ask_bot(&visit, &request, "/raid-protection/audit/fix", &body).await;
    let said = fixed.map(|answer| {
        let said = answer.get("message").and_then(Value::as_str);
        Said::Done(said.map_or_else(|| text("sa_fix_applied"), str::to_string))
    });
    answer(&engine, &visit, request, said).await
}

/// `POST /security/fixes/all`: makes all those that can't break anything.
pub async fn fix_all(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Outcome {
        applied: Vec<Named>,
        failed: Vec<Named>,
    }
    #[derive(Deserialize)]
    struct Named {
        title: String,
    }
    let path = "/raid-protection/audit/fix-all";
    let fixed = ask_bot(&visit, &request, path, &json!({})).await;
    let said = fixed.map(|answer| {
        let Outcome { applied, failed } = serde_json::from_value(answer).unwrap_or_default();
        if failed.is_empty() {
            let count = applied.len().to_string();
            return Said::Done(text_with("sa_fixes_applied", &[("count", &count)]));
        }
        let failed: Vec<&str> = failed.iter().map(|fix| fix.title.as_str()).collect();
        Said::Partly(format!(
            "{} : {}",
            text("sax_bulk_result"),
            failed.join(", ")
        ))
    });
    answer(&engine, &visit, request, said).await
}

/// What the page says once the bot has answered.
enum Said {
    Done(String),
    Partly(String),
}

async fn ask_bot(
    visit: &Visit,
    request: &Page,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    check_action(request).await?;
    visit
        .send_to_bot(Method::POST, path, body)
        .await
        .map_err(from_bot)
}

/// The page once it is fixed, or why it isn't.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    said: Result<Said, Failure>,
) -> Result<Response, Failure> {
    let asked = Asked::sent(&request);
    let page = asked.address(visit.guild_id());
    let said = match said {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    if !is_from_htmx(&request.headers) {
        match said {
            Said::Done(said) => {
                success!(request.notices => said);
            }
            Said::Partly(said) => {
                warning!(request.notices => said);
            }
        }
        return Ok(leaving_for(&request, &page));
    }
    let parts = show(engine, visit, request, asked).await?;
    Ok(match said {
        Said::Done(said) => saying(parts, &said),
        Said::Partly(said) => saying_partly(parts, &said),
    })
}

/// The page, or its parts for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
) -> Result<Response, Failure> {
    let (shell, zone, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_answer::<Answer>(async {
            security_audit::read(
                visit.engine(),
                Own(visit.member.clone()),
                query_in("/raid-protection/audit")?,
                visit.request_to("/raid-protection/audit"),
            )
            .await
        }),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let shown = answer
        .and_then(|answer| answer.report)
        .filter(|_| !is_off)
        .map(|report| shown(id, report, &asked, &zone));
    let page = OverviewPage {
        is_off,
        modules: link_to(id, "/modules"),
        here: link_to(id, PATH),
        asked,
        shown,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "overview", &page))
}

fn shown(guild: &str, report: Report, asked: &Asked, zone: &Tz) -> Shown {
    let severity_on = asked
        .severity
        .as_deref()
        .filter(|value| ["CRITICAL", "WARNING", "INFO"].contains(value));
    let category_on = asked
        .category
        .as_deref()
        .filter(|value| report.categories.iter().any(|each| each.category == *value));
    let shows_resolved = asked.resolved.as_deref() == Some("1");
    let address = |severity: Option<&str>, category: Option<&str>, resolved: bool| {
        address(guild, severity, category, resolved)
    };
    let problems: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|finding| finding.severity != "OK")
        .collect();
    let count = |name: &str| problems.iter().filter(|f| f.severity == name).count() as i64;
    let counts = [
        count("CRITICAL"),
        count("WARNING"),
        count("INFO"),
        (report.findings.len() - problems.len()) as i64,
    ];
    let safe: Vec<&&Finding> = problems
        .iter()
        .filter(|finding| finding.fix.as_ref().is_some_and(|fix| !fix.risky))
        .collect();
    let safe_points: i64 = safe.iter().map(|finding| finding.weight).sum();
    let risky = problems
        .iter()
        .filter(|finding| finding.fix.as_ref().is_some_and(|fix| fix.risky))
        .count();
    let label_of = |category: &str| {
        report
            .categories
            .iter()
            .find(|each| each.category == category)
            .map(|each| each.label.clone())
            .unwrap_or_default()
    };
    let mut categories: Vec<&CategoryScore> = report.categories.iter().collect();
    categories.sort_by_key(|each| each.score);
    let visible: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|finding| shows_resolved || finding.severity != "OK")
        .filter(|finding| severity_on.is_none_or(|on| finding.severity == on))
        .filter(|finding| category_on.is_none_or(|on| finding.category == on))
        .collect();
    let duration = if report.duration_ms < 1000 {
        format!("{} ms", report.duration_ms)
    } else {
        format!("{:.1} s", report.duration_ms as f64 / 1000.0)
    };
    let generated = report
        .generated_at
        .with_timezone(zone)
        .format("%d/%m/%Y %H:%M:%S");
    Shown {
        score: report.score,
        score_tone: score_tone(report.score),
        grade: text_with("sax_grade", &[("grade", &report.grade)]),
        ring: format!("{RING:.2}"),
        ring_offset: format!("{:.2}", RING * (1.0 - report.score as f64 / 100.0)),
        counts,
        safe_fixes: safe
            .iter()
            .map(|finding| {
                let (_, icon, tone, ..) = severity(&finding.severity);
                SafeFix {
                    title: finding.title.clone(),
                    label: finding
                        .fix
                        .as_ref()
                        .map(|fix| fix.label.clone())
                        .unwrap_or_default(),
                    icon,
                    tone,
                    weight: finding.weight,
                }
            })
            .collect(),
        safe_summary: text_with(
            "sax_safe_fixes",
            &[
                ("count", &safe.len().to_string()),
                ("points", &safe_points.to_string()),
            ],
        ),
        bulk_run: text_with("sax_bulk_run", &[("count", &safe.len().to_string())]),
        bulk_risky: (risky > 0)
            .then(|| text_with("sax_bulk_risky", &[("count", &risky.to_string())])),
        risky: (risky > 0).then(|| text_with("sax_risky_count", &[("count", &risky.to_string())])),
        done_in: text_with(
            "sax_done_in",
            &[("duration", &duration), ("date", &generated.to_string())],
        ),
        categories: categories
            .into_iter()
            .map(|each| {
                let is_on = category_on == Some(each.category.as_str());
                CategoryRow {
                    label: each.label.clone(),
                    score: each.score,
                    tone: score_tone(each.score),
                    icon: category_icon(&each.category),
                    href: address(
                        severity_on,
                        (!is_on).then_some(each.category.as_str()),
                        shows_resolved,
                    ),
                    is_on,
                    critical: each.counts.critical,
                }
            })
            .collect(),
        stats: [
            number(report.stats.member_count),
            report.stats.admin_member_count.to_string(),
            report.stats.bot_count.to_string(),
            report
                .stats
                .webhook_count
                .map_or_else(|| "-".to_string(), |count| count.to_string()),
        ],
        degraded: report.degraded.clone(),
        findings_desc: text_with(
            "sax_findings_desc",
            &[
                ("shown", &visible.len().to_string()),
                ("total", &report.findings.len().to_string()),
            ],
        ),
        severities: std::iter::once(Pill {
            label: text("sax_all"),
            href: address(None, category_on, shows_resolved),
            is_on: severity_on.is_none(),
            icon: "",
            tone: "",
        })
        .chain(["CRITICAL", "WARNING", "INFO"].into_iter().map(|name| {
            let (label, icon, tone, ..) = severity(name);
            let is_on = severity_on == Some(name);
            Pill {
                label: text(label),
                href: address((!is_on).then_some(name), category_on, shows_resolved),
                is_on,
                icon,
                tone,
            }
        }))
        .collect(),
        category: category_on.map(|on| Pill {
            label: label_of(on),
            href: address(severity_on, None, shows_resolved),
            is_on: true,
            icon: "x",
            tone: "",
        }),
        resolved: Pill {
            label: text("sax_show_resolved"),
            href: address(severity_on, category_on, !shows_resolved),
            is_on: shows_resolved,
            icon: "",
            tone: "",
        },
        findings: visible
            .into_iter()
            .map(|finding| {
                let (_, icon, tone, cap, is_wide) = severity(&finding.severity);
                FindingTile {
                    title: finding.title.clone(),
                    tone,
                    icon,
                    is_wide,
                    weight: finding.weight,
                    category: label_of(&finding.category),
                    detail: detail_parts(&finding.detail),
                    entities: finding
                        .entities
                        .iter()
                        .take(cap)
                        .map(|entity| EntityChip {
                            name: format!(
                                "{}{}",
                                match entity.kind.as_str() {
                                    "channel" => "#",
                                    "role" => "@",
                                    _ => "",
                                },
                                entity.name
                            ),
                            title: entity.detail.clone().unwrap_or_else(|| entity.id.clone()),
                        })
                        .collect(),
                    more: if cap == 0 {
                        0
                    } else {
                        finding.entities.len().saturating_sub(cap) as i64
                    },
                    recommendation: finding.recommendation.clone(),
                    fix: finding.fix.as_ref().map(|fix| FixButton {
                        label: fix.label.clone(),
                        id: finding.id.clone(),
                        confirms: fix
                            .risky
                            .then(|| format!("{}\n\n{}", fix.label, text("sax_risky_desc"))),
                    }),
                    link: finding
                        .link
                        .as_ref()
                        .map(|link| (link_to(guild, &link.href), link.label.clone())),
                }
            })
            .collect(),
        reset: address(None, None, shows_resolved),
    }
}

/// `renderDetail`: the `**bold**` and the `` `code` `` of a detail.
fn detail_parts(detail: &str) -> Vec<(&'static str, String)> {
    let mut parts = Vec::new();
    let mut rest = detail;
    loop {
        let next = [("**", "strong"), ("`", "code")]
            .into_iter()
            .filter_map(|(mark, kind)| {
                let start = rest.find(mark)?;
                let end = rest[start + mark.len()..].find(mark)?;
                (end > 0).then_some((start, mark, kind, end))
            })
            .min_by_key(|(start, ..)| *start);
        let Some((start, mark, kind, end)) = next else {
            if !rest.is_empty() {
                parts.push(("text", rest.to_string()));
            }
            return parts;
        };
        if start > 0 {
            parts.push(("text", rest[..start].to_string()));
        }
        let inner = start + mark.len();
        parts.push((kind, rest[inner..inner + end].to_string()));
        rest = &rest[inner + end + mark.len()..];
    }
}
