//! The message of an incident in the channel of the staff, closed with the decision, and
//! its thread, put away.
// Bot: reportService.ts, `buildIncidentEmbed`, `freezeIncidentMessage`.
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::Settled;
use base_discord::{
    requests::messages::{Embed, Message, edit, post},
    server_content::{
        channels,
        threads::{self, ThreadState},
    },
};
use base_web::response::Failure;
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use entities_protection::{member_report as report, report_reporter_flag as flag};
use guild_moderation::bot_texts::said;

const ACCEPTED: u32 = 0x57_f2_87;
const REFUSED: u32 = 0x2b_2d_31;
const MOST_REPORTS: u64 = 25;
const MOST_REPORTERS: usize = 10;
const MOST_REASONS: usize = 5;
const CATEGORIES: [&str; 5] = ["MESSAGE", "PROFILE", "VOICE", "DM", "SCAM"];

pub(super) async fn close(
    db: &ADb,
    settled: &Settled,
    is_anonymous: bool,
    lang: Lang,
) -> Result<(), Failure> {
    let guild_id = settled.guild_id.as_str();
    let incident = &settled.incident;
    let verdict = if settled.is_accepted {
        "rpi_verdict_accepted"
    } else {
        "rpi_verdict_refused"
    };
    let by = format!("<@{}>", settled.moderator.id);
    let verdict = said(lang, verdict, &[("mod", &by)]);

    let place = incident
        .channel_id
        .as_deref()
        .zip(incident.message_id.as_deref());
    if let Some((channel_id, message_id)) = place
        && channels::is_of_server(channel_id, guild_id).await?
    {
        let mut shown = described(db, settled, is_anonymous, lang).await?;
        let decision = said(lang, "rpi_field_decision", &[]);
        shown.fields.push((decision, verdict.clone(), false));
        // Without its buttons.
        let shown = Message::embed(shown).with_components(Vec::new());
        if let Err(error) = edit(channel_id, message_id, &shown).await {
            tracing::warn!(%error, message_id, "message d'un incident non fermé");
        }
    }
    if let Some(thread_id) = incident.thread_id.as_deref()
        && let Some(thread) = channels::to_write_in(guild_id, thread_id).await?
        && thread.is_thread()
    {
        if let Err(error) = post(&thread.id, &Message::text(verdict)).await {
            tracing::warn!(%error, thread_id, "décision non écrite dans le fil de l'incident");
        }
        let archived = ThreadState {
            is_archived: Some(true),
            ..ThreadState::default()
        };
        threads::set_state(&thread.id, archived, "").await?;
    }
    Ok(())
}

/// The incident as the bot shows it, in the colour of the decision.
async fn described(
    db: &ADb,
    settled: &Settled,
    is_anonymous: bool,
    lang: Lang,
) -> Result<Embed, DbErr> {
    let incident = &settled.incident;
    let (reports, flagged) = tokio::try_join!(
        search!(report::Entity => IncidentId eq incident.id.as_str(), desc CreatedAt)
            .limit(MOST_REPORTS)
            .all(db),
        flag::Entity::find()
            .select_only()
            .column(flag::Column::UserId)
            .filter(flag::Column::GuildId.eq(settled.data_id.as_str()))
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
    let named = if is_anonymous {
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
    if !is_anonymous && reporters.iter().any(|id| is_flagged(id)) {
        fields.push(("⚠️".to_string(), text("rpi_flagged_note"), false));
    }
    fields.extend(message_reported(settled, &reports, lang));

    let count = reports.len().to_string();
    let color = if settled.is_accepted {
        ACCEPTED
    } else {
        REFUSED
    };
    Ok(Embed {
        title: said(lang, "rpi_incident_title", &[("count", &count)]),
        description: incident.urgent.then(|| text("rpi_urgent_banner")),
        color,
        fields,
        footer: Some(format!("Incident {}", incident.id)),
        timestamp: iso_date(&incident.created_at),
        ..Embed::default()
    })
}

/// The latest message reported, with a link to it.
fn message_reported(
    settled: &Settled,
    reports: &[report::Model],
    lang: Lang,
) -> Option<(String, String, bool)> {
    let (report, place) = reports.iter().find_map(|report| {
        let channel = filled(report.channel_id.as_deref())?;
        let message = filled(report.message_id.as_deref())?;
        Some((report, format!("{channel}/{message}")))
    })?;
    let jump = said(lang, "rpi_jump", &[]);
    let guild_id = &settled.guild_id;
    let mut shown = format!("[{jump}](https://discord.com/channels/{guild_id}/{place})");
    if let Some(content) = filled(report.message_content.as_deref()) {
        shown.push_str(&format!("\n>>> {}", shortened(content, 400)));
    }
    Some((said(lang, "rpi_field_message", &[]), shown, false))
}

fn category_name(category: &str, lang: Lang) -> String {
    let known = CATEGORIES.contains(&category);
    let known = if known { category } else { "OTHER" }.to_ascii_lowercase();
    said(lang, &format!("rpi_cat_{known}"), &[])
}

fn shortened(text: &str, longest: usize) -> String {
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
