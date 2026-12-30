//! `/audit`: how well the server is protected, and what to do about it
//! (`apps/bot/src/commands/admin/audit.ts`). The dashboard shows the same report.
use runique::{
    prelude::{serde_json, *},
    translation::Lang,
};

use base_database::db::now;
use base_discord::requests::messages::{Embed, Message};
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use discord_shared::{
    calls::CommandCall,
    failures::Failed,
    language::{said, said_with},
};
use guild_raid_protection::security_audit::{Category, Finding, Scored, Severity, scored_on};

const SUCCESS: u32 = 0x57_f287;
const WARNING: u32 = 0xfe_e75c;
const DANGER: u32 = 0xed_4245;

/// Discord's own limit.
const LONGEST_VALUE: usize = 1024;
/// Discord refuses more than 6000 in all.
const LONGEST_FINDINGS: usize = 5200;
/// A field must have a name: this one can't be seen.
const NO_NAME: &str = "\u{200b}";

type Field = (String, String, bool);

pub async fn audit(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let report = scored_on(&call.engine.db, guild_id).await;
    let report = report.map_err(|failure| {
        let why = failure.said();
        tracing::error!(why, guild_id, "audit de sécurité impossible");
        Failed::Undelivered("audit de sécurité impossible")
    })?;
    let embed = shown(call.lang, &report);
    call.edit_answer(&Message::embed(embed)).await
}

fn shown(lang: Lang, report: &Scored) -> Embed {
    let score = report.score;
    let color = match score {
        80.. => SUCCESS,
        50.. => WARNING,
        _ => DANGER,
    };
    let verdict = match score {
        90.. => "score_excellent",
        80.. => "score_good",
        60.. => "score_average",
        40.. => "score_weak",
        _ => "score_critical",
    };
    let advice = if score >= 80 {
        "protected"
    } else {
        "improvements"
    };
    let heading = said_with(
        lang,
        "c1_audit_score_heading",
        &[("score", &score.to_string())],
    );
    let grade = said_with(lang, "c1_audit_grade", &[("grade", report.grade)]);
    let description = format!(
        "## {heading} · {grade} - {}\n{}",
        text(lang, verdict),
        text(lang, advice),
    );

    let mut fields = vec![categories(lang, report)];
    let (right, wrong): (Vec<&Finding>, Vec<&Finding>) = report
        .findings
        .iter()
        .partition(|finding| finding.severity == Severity::Ok);
    fields.extend(problems(lang, &wrong, length(&description)));
    if !right.is_empty() {
        let right = right.iter().map(|finding| format!("🟢 {}", finding.title));
        let right = right.collect::<Vec<_>>().join(" · ");
        fields.push(field(
            format!("✅ {}", text(lang, "compliant_points")),
            &right,
        ));
    }
    if !report.degraded.is_empty() {
        let skipped = report.degraded.iter().map(|check| format!("• {check}"));
        let skipped = skipped.collect::<Vec<_>>().join("\n");
        fields.push(field(format!("⚙️ {}", text(lang, "degraded")), &skipped));
    }
    Embed {
        title: format!("🔍 {}", text(lang, "title")),
        description: Some(description),
        color,
        fields,
        timestamp: iso_date(&now()),
        ..Embed::default()
    }
}

/// The weakest first: where to begin.
fn categories(lang: Lang, report: &Scored) -> Field {
    let mut ranked: Vec<_> = report.categories.iter().collect();
    ranked.sort_by_key(|category| category.score);
    let lines = ranked.into_iter().map(|ranked| {
        let (score, name) = (ranked.score, named(lang, ranked.category));
        format!("`{}` **{score}%** {name}", bar(score))
    });
    let lines = lines.collect::<Vec<_>>().join("\n");
    field(format!("📊 {}", text(lang, "categories")), &lines)
}

/// What is wrong, in as many fields as needed, the first ones only when there is too much:
/// `used` is what the embed already holds.
fn problems(lang: Lang, wrong: &[&Finding], mut used: usize) -> Vec<Field> {
    let mut blocks: Vec<String> = Vec::new();
    let mut block = String::new();
    let mut told = 0;
    for finding in wrong {
        let entry = described(finding);
        if used + length(&block) + length(&entry) > LONGEST_FINDINGS {
            break;
        }
        if length(&block) + length(&entry) + 2 > LONGEST_VALUE && !block.is_empty() {
            used += length(&block);
            blocks.push(std::mem::take(&mut block));
        }
        if !block.is_empty() {
            block.push_str("\n\n");
        }
        block.push_str(&entry);
        told += 1;
    }
    if !block.is_empty() {
        blocks.push(block);
    }
    if told < wrong.len() {
        let count = (wrong.len() - told).to_string();
        blocks.push(said_with(lang, "c1_audit_truncated", &[("count", &count)]));
    }
    let first = format!("⚠️ {}", text(lang, "fix_points"));
    let names = std::iter::once(first).chain(std::iter::repeat(NO_NAME.to_string()));
    let fields = names.zip(blocks);
    fields.map(|(name, block)| (name, block, false)).collect()
}

fn described(finding: &Finding) -> String {
    let icon = match finding.severity {
        Severity::Critical => "🔴",
        Severity::Warning => "🟠",
        Severity::Info => "🔵",
        Severity::Ok => "🟢",
    };
    let Finding {
        title,
        detail,
        recommendation,
        weight,
        ..
    } = finding;
    let advice = recommendation
        .as_deref()
        .filter(|advice| !advice.is_empty());
    let advice = advice.map_or_else(String::new, |advice| format!("\n> 💡 {advice}"));
    format!("{icon} **{title}** `-{weight}`\n{detail}{advice}")
}

/// `███████░░░` for 70.
fn bar(score: i64) -> String {
    let full = Ord::min(usize::try_from((score + 5) / 10).unwrap_or(0), 10);
    format!("{}{}", "█".repeat(full), "░".repeat(10 - full))
}

/// Its texts bear the name the dashboard reads.
fn named(lang: Lang, category: Category) -> String {
    let name = serde_json::to_value(category).unwrap_or_default();
    text(lang, &format!("cat_{}", name.as_str().unwrap_or_default()))
}

fn field(name: String, value: &str) -> Field {
    (name, cut_text(value, LONGEST_VALUE).to_string(), false)
}

fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("c1_audit_{name}"))
}
