//! What the staff keeps an eye on: reports, suspects, alerts, workflows.
use chrono::TimeDelta;
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{QueryTrait, Select};

use super::{Queue, Waiting, first_of, severity_after};
use crate::tasks::{LONGEST_TITLE, Preview, Severity, Subject, first_filled, shortened};
use entities_automations::{workflow, workflow_execution as execution};
use entities_channels::{
    channel_health_alert as health_alert, channel_health_alert::ChannelHealthAlertStatus,
};
use entities_sanctions::{
    linked_account as link,
    linked_account::LinkedAccountStatus,
    sanction::{self, SanctionStatus, SanctionType},
    sanction_report as report,
};
use entities_servers::member_profile as profile;
use sea_query::{ExprTrait, Order};

/// Past this, the bot tells the managers a report is missing.
const REPORT_ESCALATED_DAYS: i64 = 7;

/// Older sanctions are past catching up.
const REPORT_EXPECTED_DAYS: i64 = 30;

/// The recent sanctions that need a report and have none.
pub(crate) fn without_report(data_id: &str, now: NaiveDateTime) -> Select<sanction::Entity> {
    use sanction::{Column, Entity};
    let its_reports = report::Entity::find()
        .select_only()
        .column(report::Column::Id)
        .filter(
            Expr::col((report::Entity, report::Column::SanctionId)).equals((Entity, Column::Id)),
        )
        .into_query();
    Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Kind.is_in([
            SanctionType::Ban,
            SanctionType::TempBan,
            SanctionType::Kick,
            SanctionType::Timeout,
        ]))
        .filter(Column::Status.ne(SanctionStatus::Failed))
        .filter(Column::ArchivedAt.is_null())
        .filter(Column::CreatedAt.gte(now - TimeDelta::days(REPORT_EXPECTED_DAYS)))
        .filter(Expr::not_exists(its_reports))
}

pub(super) async fn missing_reports(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use sanction::Column;
    type Row = (
        String,
        SanctionType,
        Option<String>,
        String,
        Option<String>,
        NaiveDateTime,
    );
    let found: Waiting<Row> = first_of(
        db,
        without_report(data_id, now),
        [
            Column::Id,
            Column::Kind,
            Column::TargetTag,
            Column::TargetUserId,
            Column::ModeratorTag,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.5);
    Ok(found.task(
        Subject::SanctionReportsMissing,
        severity_after(
            REPORT_ESCALATED_DAYS,
            oldest,
            now,
            Severity::Critical,
            Severity::Warning,
        ),
        "/security/sanctions",
        oldest,
        |(id, kind, tag, user_id, moderator, at)| {
            let target = first_filled(&[tag.as_deref()]).unwrap_or(&user_id);
            let by = first_filled(&[moderator.as_deref()])
                .map(|moderator| format!(" {}", tf("api.home_sanction_by", &[moderator])))
                .unwrap_or_default();
            let label = format!("{} · {target}{by}", kind.db_value());
            Preview::new(id, label, Some(&at))
        },
    ))
}

/// Those suspected to be someone else's second account. Once gone, there is
/// nothing left to decide.
pub(super) async fn suspects(db: &ADb, data_id: &str) -> Queue {
    use profile::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::IsSuspectedDc.eq(true))
        .filter(Column::GuildLeftAt.is_null());
    type Row = (
        String,
        Option<String>,
        Option<String>,
        Option<NaiveDateTime>,
    );
    let found: Waiting<Row> = first_of(
        db,
        queue,
        [
            Column::UserId,
            Column::DisplayName,
            Column::Username,
            Column::LastDcAlertAt,
        ],
        (Column::LastDcAlertAt, Order::Desc),
    )
    .await?;
    Ok(found.task(
        Subject::AltDetections,
        Severity::Warning,
        "/security/accounts/detections",
        None,
        |(user_id, display_name, username, at)| {
            let name = first_filled(&[display_name.as_deref(), username.as_deref()])
                .unwrap_or(&user_id)
                .to_string();
            Preview::new(user_id, name, at.as_ref())
        },
    ))
}

/// Counted without naming anyone.
pub(super) async fn links_to_confirm(db: &ADb, data_id: &str) -> Queue {
    use link::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(LinkedAccountStatus::Pending));
    let found: Waiting<(String, NaiveDateTime)> = first_of(
        db,
        queue,
        [Column::Id, Column::CreatedAt],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.1);
    let unnamed = Waiting::<(String, NaiveDateTime)> {
        count: found.count,
        first: Vec::new(),
    };
    Ok(unnamed.task(
        Subject::AltLinksPending,
        Severity::Warning,
        "/security/accounts/links",
        oldest,
        |(id, at)| Preview::new(id, String::new(), Some(&at)),
    ))
}

pub(super) async fn health_alerts(db: &ADb, data_id: &str) -> Queue {
    use health_alert::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(ChannelHealthAlertStatus::Pending));
    let found: Waiting<(String, String, Option<String>, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::ChannelId,
            Column::ChannelName,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::ChannelHealthAlerts,
        Severity::Info,
        "/channel-health/alerts",
        oldest,
        |(id, channel_id, name, at)| {
            let name = first_filled(&[name.as_deref()]).unwrap_or(&channel_id);
            Preview::new(id, format!("#{name}"), Some(&at))
        },
    ))
}

/// The automations that failed since yesterday, the latest first.
pub(super) async fn workflow_failures(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use execution::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq("FAILED"))
        .filter(Column::StartedAt.gte(now - TimeDelta::days(1)));
    let found: Waiting<(String, String, NaiveDateTime)> = first_of(
        db,
        queue,
        [Column::Id, Column::WorkflowId, Column::StartedAt],
        (Column::StartedAt, Order::Desc),
    )
    .await?;
    let mut names: HashMap<String, String> = HashMap::new();
    if !found.first.is_empty() {
        let ids: Vec<&str> = found.first.iter().map(|row| row.1.as_str()).collect();
        let named: Vec<(String, String)> = workflow::Entity::find()
            .select_only()
            .columns([workflow::Column::Id, workflow::Column::Name])
            .filter(workflow::Column::Id.is_in(ids))
            .into_tuple()
            .all(db)
            .await?;
        names.extend(named);
    }
    Ok(found.task(
        Subject::WorkflowFailures,
        Severity::Warning,
        "/workflows",
        None,
        |(id, workflow_id, at)| {
            let name = names.get(&workflow_id).map_or("", String::as_str);
            Preview::new(id, shortened(name, LONGEST_TITLE), Some(&at))
        },
    ))
}
