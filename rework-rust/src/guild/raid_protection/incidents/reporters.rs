//! Who reported, told what came of it; those refused too often are marked, blocked or
//! sanctioned, as the server chose.
// Bot: reportService.ts, `reporterNotice`, `checkReporterAbuse`.
use runique::chrono::TimeDelta;
use runique::{prelude::*, translation::Lang};

use super::decision::Settled;
use base_database::db::{create_or_change, now};
use base_discord::server_content::server::{self, User};
use base_web::response::Failure;
use entities_protection::{
    member_report as report, raid_protection_config::Model as Settings,
    report_reporter_flag as flag,
};
use guild_moderation::{
    applied_sanctions::{self, Deed, Order, Person, Reach},
    bot_texts::said,
};
use member_notifications::{
    kinds,
    sending::{Notice, Severity, Ways, send_to_each},
};

const SILENCED_FOR: TimeDelta = TimeDelta::hours(1);

pub(super) async fn answer(
    db: &ADb,
    settled: &Settled,
    settings: &Settings,
    lang: Lang,
) -> Result<(), Failure> {
    let reporters: Vec<String> = report::Entity::find()
        .select_only()
        .column(report::Column::ReporterId)
        .distinct()
        .filter(report::Column::IncidentId.eq(settled.incident.id.as_str()))
        .into_tuple()
        .all(db)
        .await?;
    tell(db, settled, settings, &reporters, lang).await;
    if settled.is_accepted {
        return Ok(());
    }
    for reporter_id in &reporters {
        if let Err(error) = watch(db, settled, settings, reporter_id, lang).await {
            tracing::warn!(?error, reporter_id, "contrôle d'un signalant en échec");
        }
    }
    Ok(())
}

async fn tell(db: &ADb, settled: &Settled, settings: &Settings, reporters: &[String], lang: Lang) {
    let text = match settings.reports_notify_reporter.as_str() {
        "OFF" => return,
        "HANDLED" => "rpi_dm_handled",
        _ if settled.is_accepted => "rpi_dm_accepted",
        _ => "rpi_dm_refused",
    };
    let guild_id = settled.guild_id.as_str();
    let server = server::server(guild_id).await.ok();
    let name = server.as_deref().and_then(Option::as_ref);
    let name = name.map_or(guild_id, |server| server.name.as_str());
    let mut message = said(lang, text, &[("guild", name)]);
    if settings.reports_notify_reporter == "DETAILED"
        && let Some(note) = settled.incident.note.as_deref()
    {
        message.push('\n');
        message.push_str(&said(lang, "rpi_dm_note", &[("note", note)]));
    }
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &kinds::REPORT_UPDATED,
        title: &said(lang, "rpi_dm_title", &[]),
        message: &message,
        severity: Severity::Info,
        link: None,
        actor_id: None,
        data: None,
    };
    let reporters = reporters.iter().map(String::as_str);
    send_to_each(db, reporters, &notice, Ways::default).await;
}

/// Acts each time the reports refused reach a multiple of the threshold: neither at every
/// refusal after it, nor only once.
async fn watch(
    db: &ADb,
    settled: &Settled,
    settings: &Settings,
    reporter_id: &str,
    lang: Lang,
) -> Result<(), Failure> {
    let action = settings.reports_abuse_action.as_str();
    if !matches!(action, "FLAG" | "BLOCK" | "WARN" | "TIMEOUT") {
        return Ok(());
    }
    let days = i64::from(settings.reports_abuse_window_days.max(1));
    let since = now() - TimeDelta::days(days);
    let data_id = settled.incident.guild_id.as_str();
    let refused = search!(report::Entity =>
        GuildId eq data_id, ReporterId eq reporter_id,
        Status eq "DISMISSED", HandledAt gte since)
    .count(db)
    .await?;
    let threshold = u64::from(settings.reports_abuse_threshold.max(1).unsigned_abs());
    if refused < threshold || !refused.is_multiple_of(threshold) {
        return Ok(());
    }

    let mut mark = flag::ActiveModel {
        guild_id: Set(data_id.to_string()),
        user_id: Set(reporter_id.to_string()),
        refused: Set(i32::try_from(refused).unwrap_or(i32::MAX)),
        flagged_at: Set(now()),
        ..Default::default()
    };
    // Whoever is already blocked stays so.
    if action == "BLOCK" {
        mark.blocked = Set(true);
    }
    create_or_change(db, mark, &[flag::Column::GuildId, flag::Column::UserId]).await?;

    let deed = match action {
        "WARN" => Deed::Warn { weight: None },
        "TIMEOUT" => Deed::TimeOut {
            lasts: SILENCED_FOR,
        },
        _ => return Ok(()),
    };
    let account = server::ask_user(reporter_id).await.ok().flatten();
    let tag = account
        .as_ref()
        .map_or_else(|| reporter_id.to_string(), User::tag);
    let count = refused.to_string();
    let order = Order {
        guild_id: &settled.guild_id,
        target: &Person::new(reporter_id, tag),
        moderator: &Person::bot().await?,
        reason: &said(lang, "rpi_abuse_reason", &[("count", &count)]),
        reason_on_discord: None,
        evidence_links: &[],
        reach: Reach::Everywhere,
    };
    applied_sanctions::apply(db, order, deed).await?;
    Ok(())
}
