//! The report as the page shows it.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked,
    finding_tile::{FindingTile, finding_tile},
    report::{CategoryScore, Finding, Report},
    report_filters::{Picked, Pill, resolved_pill, severity, severity_pills},
};
use tools::writing::translated_texts::{number, text_with};

/// The circumference of the score's ring, its radius being 52.
const RING: f64 = 2.0 * std::f64::consts::PI * 52.0;

#[derive(Serialize)]
pub(super) struct Shown<'a> {
    score: i64,
    /// `ok`, `fair`, `poor` or `bad`: its colour.
    score_tone: &'static str,
    grade: String,
    ring: String,
    ring_offset: String,
    counts: [i64; 4],
    safe_fixes: Vec<SafeFix<'a>>,
    safe_summary: String,
    bulk_run: String,
    bulk_risky: Option<String>,
    risky: Option<String>,
    done_in: String,
    categories: Vec<CategoryRow<'a>>,
    stats: [String; 4],
    degraded: &'a [String],
    findings_desc: String,
    severities: Vec<Pill<'a>>,
    /// The category picked, to take it off.
    pub(super) category: Option<Pill<'a>>,
    pub(super) resolved: Pill<'a>,
    findings: Vec<FindingTile<'a>>,
    reset: String,
}

#[derive(Serialize)]
struct SafeFix<'a> {
    title: &'a str,
    label: &'a str,
    icon: &'static str,
    tone: &'static str,
    weight: i64,
}

#[derive(Serialize)]
struct CategoryRow<'a> {
    label: &'a str,
    score: i64,
    tone: &'static str,
    icon: &'static str,
    href: String,
    is_on: bool,
    critical: i64,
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

pub(super) fn shown_report<'a>(
    guild: &str,
    report: &'a Report,
    asked: &Asked,
    zone: &Tz,
) -> Shown<'a> {
    let picked = Picked::of(guild, asked, report);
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
    let label_of = |category: &str| -> &'a str {
        report
            .categories
            .iter()
            .find(|each| each.category == category)
            .map_or("", |each| each.label.as_str())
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
        categories: category_rows(report, &picked),
        stats: [
            number(report.stats.member_count),
            report.stats.admin_member_count.to_string(),
            report.stats.bot_count.to_string(),
            report
                .stats
                .webhook_count
                .map_or_else(|| "-".to_string(), |count| count.to_string()),
        ],
        degraded: &report.degraded,
        findings_desc: text_with(
            "sax_findings_desc",
            &[
                ("shown", &visible.len().to_string()),
                ("total", &report.findings.len().to_string()),
            ],
        ),
        severities: severity_pills(&picked),
        category: picked.category.map(|on| Pill {
            label: label_of(on).into(),
            href: picked.address(picked.severity, None, picked.shows_resolved),
            is_on: true,
            icon: "x",
            tone: "",
        }),
        resolved: resolved_pill(&picked),
        findings: visible
            .into_iter()
            .map(|finding| finding_tile(finding, label_of(&finding.category), guild))
            .collect(),
        reset: picked.address(None, None, picked.shows_resolved),
    }
}

fn duration_of(milliseconds: i64) -> String {
    if milliseconds < 1000 {
        format!("{} ms", milliseconds)
    } else {
        format!("{:.1} s", milliseconds as f64 / 1000.0)
    }
}

fn safe_fix(finding: &Finding) -> SafeFix<'_> {
    let (_, icon, tone, ..) = severity(&finding.severity);
    SafeFix {
        title: &finding.title,
        label: finding.fix.as_ref().map_or("", |fix| &fix.label),
        icon,
        tone,
        weight: finding.weight,
    }
}

/// The categories, the weakest first.
fn category_rows<'a>(report: &'a Report, picked: &Picked<'_>) -> Vec<CategoryRow<'a>> {
    let mut categories: Vec<&CategoryScore> = report.categories.iter().collect();
    categories.sort_by_key(|each| each.score);
    categories
        .into_iter()
        .map(|each| {
            let is_on = picked.category == Some(each.category.as_str());
            CategoryRow {
                label: &each.label,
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
