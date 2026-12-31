//! An incident as the staff sees it, open or decided.
// Bot: reportService.ts, `buildIncidentEmbed`, `categoryLabel`.
use runique::{prelude::*, translation::Lang};

use base_discord::requests::messages::Embed;
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use entities_protection::{
    member_report as report, report_incident as incident, report_reporter_flag as flag,
};
use guild_moderation::bot_texts::said;

const MOST_REPORTS: u64 = 25;
const MOST_REPORTERS: usize = 10;
const MOST_REASONS: usize = 5;
/// For what is in none of the others.
pub const OTHER: &str = "OTHER";
/// What a report can be about: only a message has the first one.
pub const CATEGORIES: [&str; 6] = ["MESSAGE", "PROFILE", "VOICE", "DM", "SCAM", OTHER];

/// How an incident is drawn.
pub struct Look<'a> {
    /// The server the message reported is on.
    pub guild_id: &'a str,
    pub is_anonymous: bool,
    pub color: u32,
    pub lang: Lang,
}

pub async fn described(
    db: &ADb,
    incident: &incident::Model,
    look: &Look<'_>,
) -> Result<Embed, DbErr> {
    let lang = look.lang;
    let (reports, flagged) = tokio::try_join!(
        search!(report::Entity => IncidentId eq incident.id.as_str(), desc CreatedAt)
            .limit(MOST_REPORTS)
            .all(db),
        flag::Entity::find()
            .select_only()
            .column(flag::Column::UserId)
            .filter(flag::Column::GuildId.eq(incident.guild_id.as_str()))
            .into_tuple::<String>()
            .all(db),
    )?;
    let text = |key: &str| said(lang, key, &[]);
    let mut reporters: Vec<&str> = Vec::new();
    for report in &reports {
        if !reporters.contains(&report.reporter_id.as_str()) {
            reporters.push(&report.reporter_id);
        }
    }
    let is_flagged = |id: &str| flagged.iter().any(|flagged| flagged == id);
    let named = if look.is_anonymous {
        let count = reporters.len().to_string();
        said(lang, "rpi_anonymous", &[("count", &count)])
    } else {
        let named = reporters.iter().take(MOST_REPORTERS).map(|id| {
            let mark = if is_flagged(id) { " ⚠️" } else { "" };
            format!("<@{id}>{mark}")
        });
        named.collect::<Vec<_>>().join(", ")
    };
    let reasons = reports.iter().take(MOST_REASONS).map(|report| {
        let category = category_name(&report.category, lang);
        format!("• **{category}** : {}", shortened(&report.reason, 180))
    });
    let reasons = shortened(&reasons.collect::<Vec<_>>().join("\n"), 1024);

    let target = &incident.target_id;
    let mut fields = vec![
        (
            text("rpi_field_target"),
            format!("<@{target}> (`{target}`)"),
            true,
        ),
        (text("rpi_field_reporters"), or_dash(named), true),
        (text("rpi_field_reasons"), or_dash(reasons), false),
    ];
    if incident.preventive_sanction_id.is_some() {
        let applied = text("rpi_preventive_applied");
        fields.push((text("rpi_field_preventive"), applied, false));
    }
    if !look.is_anonymous && reporters.iter().any(|id| is_flagged(id)) {
        fields.push(("⚠️".to_string(), text("rpi_flagged_note"), false));
    }
    fields.extend(message_reported(look, &reports));

    let count = reports.len().to_string();
    Ok(Embed {
        title: said(lang, "rpi_incident_title", &[("count", &count)]),
        description: incident.urgent.then(|| text("rpi_urgent_banner")),
        color: look.color,
        fields,
        footer: Some(format!("Incident {}", incident.id)),
        timestamp: iso_date(&incident.created_at),
        ..Embed::default()
    })
}

/// The latest message reported, with a link to it.
fn message_reported(look: &Look<'_>, reports: &[report::Model]) -> Option<(String, String, bool)> {
    let (report, place) = reports.iter().find_map(|report| {
        let channel = filled(report.channel_id.as_deref())?;
        let message = filled(report.message_id.as_deref())?;
        Some((report, format!("{channel}/{message}")))
    })?;
    let jump = said(look.lang, "rpi_jump", &[]);
    let guild_id = look.guild_id;
    let mut shown = format!("[{jump}](https://discord.com/channels/{guild_id}/{place})");
    if let Some(content) = filled(report.message_content.as_deref()) {
        shown.push_str(&format!("\n>>> {}", shortened(content, 400)));
    }
    Some((said(look.lang, "rpi_field_message", &[]), shown, false))
}

/// What a report is about, in words.
pub fn category_name(category: &str, lang: Lang) -> String {
    let known = CATEGORIES.contains(&category);
    let known = if known { category } else { OTHER }.to_ascii_lowercase();
    said(lang, &format!("rpi_cat_{known}"), &[])
}

/// `text` within `longest`, three dots telling that it goes on.
pub fn shortened(text: &str, longest: usize) -> String {
    const CUT: &str = "...";

    if length(text) <= longest {
        text.to_string()
    } else {
        format!("{}{CUT}", cut_text(text, longest - CUT.len()))
    }
}

fn filled(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.is_empty())
}

fn or_dash(text: String) -> String {
    if text.is_empty() {
        "-".to_string()
    } else {
        text
    }
}
