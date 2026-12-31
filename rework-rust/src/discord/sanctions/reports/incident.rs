//! The incident a report joins or opens, and the silence a trusted member gives until the
//! staff decides.
// Bot: reportService.ts, `createMemberReport`, `applyPreventiveTimeout`;
// reportIncidentPolicy.ts, `pickIncidentToMerge`.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::TransactionTrait;

use base_database::db::now;
use base_discord::server_content::server::{self, Member};
use base_web::response::Failure;
use base_writing::sent_values::date_in;
use discord_shared::calls::Call;
use entities_protection::{
    member_report as report, raid_protection_config::Model as Settings, report_incident as incident,
};
use entities_sanctions::sanction;
use guild_moderation::applied_sanctions::{Deed, Order, Person, Reach, apply};
use guild_raid_protection::incidents::{CATEGORIES, OTHER, PREVENTIVE_PREFIX, cleaned, shortened};

use super::{LONGEST_REASON, new_report::NewReport};

const OPEN: &str = "OPEN";
const MESSAGE: &str = "MESSAGE";
const SILENCED_FOR: TimeDelta = TimeDelta::hours(24);
const LONGEST_CONTENT: usize = 1000;

pub struct Written {
    pub incident: incident::Model,
    pub report: report::Model,
    /// Whether the incident was already open.
    pub has_joined: bool,
}

/// Writes the report in the incident it joins, else in a new one.
pub async fn write(
    db: &ADb,
    data_id: &str,
    reporter_id: &str,
    settings: &Settings,
    sent: &NewReport<'_>,
) -> Result<Written, DbErr> {
    let at = now();
    let former = to_join(db, data_id, settings, sent.target_id, at).await?;
    let changes = db.begin().await?;
    let mut joined = None;
    if let Some(former) = former {
        let mut change = incident::ActiveModel {
            last_report_at: Set(at),
            ..Default::default()
        };
        if sent.is_urgent {
            change.urgent = Set(true);
        }
        // Unless the staff decided it meanwhile: the report would wait there for good.
        let changed = incident::Entity::update_many()
            .set(change)
            .filter(incident::Column::Id.eq(former))
            .filter(incident::Column::Status.eq(OPEN))
            .exec_with_returning(&changes)
            .await?;
        joined = changed.into_iter().next();
    }
    let has_joined = joined.is_some();
    let incident = match joined {
        Some(joined) => joined,
        None => {
            incident::ActiveModel {
                guild_id: Set(data_id.to_string()),
                target_id: Set(sent.target_id.to_string()),
                urgent: Set(sent.is_urgent),
                last_report_at: Set(at),
                ..Default::default()
            }
            .insert(&changes)
            .await?
        }
    };

    let reason = cleaned(sent.reason, LONGEST_REASON.into());
    let (channel_id, message_id) = sent.place.unzip();
    let category = match sent.category.as_deref() {
        _ if sent.place.is_some() => MESSAGE,
        Some(category) if CATEGORIES.contains(&category) => category,
        _ => OTHER,
    };
    let content = sent.content.as_deref();
    let report = report::ActiveModel {
        guild_id: Set(data_id.to_string()),
        reporter_id: Set(reporter_id.to_string()),
        target_id: Set(sent.target_id.to_string()),
        reason: Set(if reason.is_empty() {
            "-".to_string()
        } else {
            reason
        }),
        category: Set(category.to_string()),
        urgent: Set(sent.is_urgent),
        incident_id: Set(Some(incident.id.clone())),
        channel_id: Set(channel_id.map(str::to_string)),
        message_id: Set(message_id.map(str::to_string)),
        message_content: Set(content.map(|content| shortened(content, LONGEST_CONTENT))),
        ..Default::default()
    }
    .insert(&changes)
    .await?;
    changes.commit().await?;
    Ok(Written {
        incident,
        report,
        has_joined,
    })
}

/// The incident still open against the member, when the server groups the reports.
async fn to_join(
    db: &ADb,
    data_id: &str,
    settings: &Settings,
    target_id: &str,
    at: NaiveDateTime,
) -> Result<Option<String>, DbErr> {
    let grouping = settings.reports_grouping.as_str();
    if grouping == "OFF" {
        return Ok(None);
    }
    let latest = search!(incident::Entity =>
        GuildId eq data_id, TargetId eq target_id, Status eq OPEN, desc LastReportAt)
    .first(db)
    .await?;
    let window = TimeDelta::hours(settings.reports_grouping_window_h.max(1).into());
    let latest =
        latest.filter(|latest| grouping != "WINDOW" || at - latest.last_report_at <= window);
    Ok(latest.map(|latest| latest.id))
}

/// Silences the member until the staff decides; `false` when nothing was done.
pub async fn silence(
    call: &Call,
    guild_id: &str,
    incident: &mut incident::Model,
    reason: &str,
) -> bool {
    let user_id = incident.target_id.as_str();
    let given = match give(call, guild_id, user_id, reason).await {
        Ok(Some(given)) => given,
        Ok(None) => return false,
        Err(error) => {
            tracing::warn!(?error, guild_id, user_id, "silence préventif impossible");
            return false;
        }
    };
    let noted = incident::ActiveModel {
        id: Set(incident.id.clone()),
        preventive_sanction_id: Set(Some(given.id)),
        ..Default::default()
    };
    match noted.update(&call.engine.db).await {
        Ok(noted) => {
            *incident = noted;
            true
        }
        Err(error) => {
            let id = &incident.id;
            tracing::error!(%error, guild_id, id, "silence préventif non lié à son incident");
            false
        }
    }
}

async fn give(
    call: &Call,
    guild_id: &str,
    user_id: &str,
    reason: &str,
) -> Result<Option<sanction::Model>, Failure> {
    let Some(target) = server::ask_member(guild_id, user_id).await? else {
        return Ok(None);
    };
    // It would shorten the silence of a moderator, and a refusal would then lift it.
    if is_silenced_longer(&target) {
        return Ok(None);
    }
    let name = &call.user.name;
    let reason = shortened(reason, 300);
    let order = Order {
        guild_id,
        target: &Person::from(&target),
        // In the name of the bot: a trusted member isn't a moderator, whose report is
        // waited for. The reason names them.
        moderator: &Person::bot().await?,
        reason: &format!("{PREVENTIVE_PREFIX} @{name} : {reason}"),
        reason_on_discord: None,
        evidence_links: &[],
        reach: Reach::Copy { group_id: None },
    };
    let lasts = SILENCED_FOR;
    apply(&call.engine.db, order, Deed::TimeOut { lasts }).await
}

fn is_silenced_longer(member: &Member) -> bool {
    let until = member.communication_disabled_until.as_deref();
    until
        .and_then(date_in)
        .is_some_and(|until| until > now() + SILENCED_FOR)
}
