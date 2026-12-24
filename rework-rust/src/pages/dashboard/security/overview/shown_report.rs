//! The report as the page shows it.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked, address,
    report::{CategoryScore, Finding, Report},
};
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::translated_texts::{number, text, text_with},
};

/// The circumference of the score's ring, its radius being 52.
const RING: f64 = 2.0 * std::f64::consts::PI * 52.0;

#[derive(Serialize)]
pub(super) struct Shown {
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
    pub(super) category: Option<Pill>,
    pub(super) resolved: Pill,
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
pub(super) struct Pill {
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
pub(super) fn severity(name: &str) -> (&'static str, &'static str, &'static str, usize, bool) {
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

pub(super) fn shown_report(guild: &str, report: Report, asked: &Asked, zone: &Tz) -> Shown {
    let picked = Picked::of(guild, asked, &report);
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
    let visible: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|finding| picked.shows(finding))
        .collect();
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
        safe_fixes: safe.iter().map(|finding| safe_fix(finding)).collect(),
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
            &[
                ("duration", &duration_of(report.duration_ms)),
                ("date", &generated.to_string()),
            ],
        ),
        categories: category_rows(&report, &picked),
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
        severities: severity_pills(&picked),
        category: picked.category.map(|on| Pill {
            label: label_of(on),
            href: picked.address(picked.severity, None, picked.shows_resolved),
            is_on: true,
            icon: "x",
            tone: "",
        }),
        resolved: Pill {
            label: text("sax_show_resolved"),
            href: picked.address(picked.severity, picked.category, !picked.shows_resolved),
            is_on: picked.shows_resolved,
            icon: "",
            tone: "",
        },
        findings: visible
            .into_iter()
            .map(|finding| finding_tile(finding, label_of(&finding.category), guild))
            .collect(),
        reset: picked.address(None, None, picked.shows_resolved),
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

/// What the address picks in the report.
struct Picked<'a> {
    guild: &'a str,
    severity: Option<&'a str>,
    category: Option<&'a str>,
    shows_resolved: bool,
}

impl<'a> Picked<'a> {
    fn of(guild: &'a str, asked: &'a Asked, report: &Report) -> Self {
        Self {
            guild,
            severity: asked
                .severity
                .as_deref()
                .filter(|value| ["CRITICAL", "WARNING", "INFO"].contains(value)),
            category: asked
                .category
                .as_deref()
                .filter(|value| report.categories.iter().any(|each| each.category == *value)),
            shows_resolved: asked.resolved.as_deref() == Some("1"),
        }
    }

    fn address(&self, severity: Option<&str>, category: Option<&str>, resolved: bool) -> String {
        address(self.guild, severity, category, resolved)
    }

    fn shows(&self, finding: &Finding) -> bool {
        (self.shows_resolved || finding.severity != "OK")
            && self.severity.is_none_or(|on| finding.severity == on)
            && self.category.is_none_or(|on| finding.category == on)
    }
}

fn duration_of(milliseconds: i64) -> String {
    if milliseconds < 1000 {
        format!("{} ms", milliseconds)
    } else {
        format!("{:.1} s", milliseconds as f64 / 1000.0)
    }
}

fn safe_fix(finding: &Finding) -> SafeFix {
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
}

/// The categories, the weakest first.
fn category_rows(report: &Report, picked: &Picked<'_>) -> Vec<CategoryRow> {
    let mut categories: Vec<&CategoryScore> = report.categories.iter().collect();
    categories.sort_by_key(|each| each.score);
    categories
        .into_iter()
        .map(|each| {
            let is_on = picked.category == Some(each.category.as_str());
            CategoryRow {
                label: each.label.clone(),
                score: each.score,
                tone: score_tone(each.score),
                icon: category_icon(&each.category),
                href: picked.address(
                    picked.severity,
                    (!is_on).then_some(each.category.as_str()),
                    picked.shows_resolved,
                ),
                is_on,
                critical: each.counts.critical,
            }
        })
        .collect()
}

fn severity_pills(picked: &Picked<'_>) -> Vec<Pill> {
    std::iter::once(Pill {
        label: text("sax_all"),
        href: picked.address(None, picked.category, picked.shows_resolved),
        is_on: picked.severity.is_none(),
        icon: "",
        tone: "",
    })
    .chain(["CRITICAL", "WARNING", "INFO"].into_iter().map(|name| {
        let (label, icon, tone, ..) = severity(name);
        let is_on = picked.severity == Some(name);
        Pill {
            label: text(label),
            href: picked.address(
                (!is_on).then_some(name),
                picked.category,
                picked.shows_resolved,
            ),
            is_on,
            icon,
            tone,
        }
    }))
    .collect()
}

fn finding_tile(finding: &Finding, category: String, guild: &str) -> FindingTile {
    let (_, icon, tone, cap, is_wide) = severity(&finding.severity);
    FindingTile {
        title: finding.title.clone(),
        tone,
        icon,
        is_wide,
        weight: finding.weight,
        category,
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
}
