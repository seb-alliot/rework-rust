//! Sanctions, reports, ban appeals, linked accounts and security checks.
use std::borrow::Cow;

use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::{Condition, DerivePartialModel};

use super::{Actor, Event, MODERATION, Page, shortened, span};
use entities_protection::{
    member_report as report, security_verification as verification,
    security_verification::VerificationStatus,
};
use entities_sanctions::{
    ban_appeal as appeal,
    ban_appeal::BanAppealStatus,
    linked_account::{self, LinkedAccountStatus, LinkedAccountType},
    sanction::{self, SanctionType},
};

const SANCTIONS_PAGE: &str = "/security/sanctions?sanction=";
const APPEALS_PAGE: &str = "/security/sanctions/appeals";
const REPORTS_PAGE: &str = "/security/anti-raid/queues";

/// What the timeline reads of a sanction.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "sanction::Entity")]
struct Given {
    id: String,
    kind: SanctionType,
    moderator_user_id: String,
    moderator_tag: Option<String>,
    reason: String,
    duration_seconds: Option<i32>,
    resolved_at: Option<NaiveDateTime>,
    resolution_note: Option<String>,
    archived_at: Option<NaiveDateTime>,
    created_at: NaiveDateTime,
}

pub async fn sanctions(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let sanctions = sanction::Entity::find()
        .filter(sanction::Column::GuildId.eq(page.servers.data))
        .filter(sanction::Column::TargetUserId.eq(page.user_id))
        .filter(sanction::Column::CreatedAt.lt(page.before))
        .order_by_desc(sanction::Column::CreatedAt)
        .limit(page.size)
        .into_partial_model::<Given>()
        .all(db)
        .await?;

    let mut events = Vec::new();
    for sanction in sanctions {
        let name = sanction_name(&sanction.kind);
        let mut title = name.to_string();
        if let Some(duration) = sanction
            .duration_seconds
            .and_then(|seconds| span(seconds.into()))
        {
            title = format!("{title} ({duration})");
        }
        if sanction.archived_at.is_some() {
            title = format!("{title} · {}", t("api.member_event_archived"));
        }
        let is_warn = matches!(sanction.kind, SanctionType::Warn);
        let link = format!("{SANCTIONS_PAGE}{}", sanction.id);
        events.push(
            Event::new(
                MODERATION,
                "sanction.applied",
                format!("sanction:{}", sanction.id),
                sanction.created_at,
                title,
            )
            .described(shortened(Some(&sanction.reason)))
            .by(Actor::known(
                sanction.moderator_user_id,
                sanction.moderator_tag,
            ))
            .linked(link.clone())
            .toned(if is_warn { "warning" } else { "danger" }),
        );

        let ends = matches!(
            sanction.kind,
            SanctionType::Ban | SanctionType::TempBan | SanctionType::Timeout
        );
        if let Some(lifted) = sanction
            .resolved_at
            .filter(|lifted| ends && *lifted < page.before)
        {
            events.push(
                Event::new(
                    MODERATION,
                    "sanction.revoked",
                    format!("sanction-end:{}", sanction.id),
                    lifted,
                    tf("api.member_event_sanction_lifted", &[name]),
                )
                .described(shortened(sanction.resolution_note.as_deref()))
                .linked(link),
            );
        }
    }
    Ok(events)
}

/// The name of a kind of sanction; its raw value for one without a name.
fn sanction_name(kind: &SanctionType) -> Cow<'static, str> {
    let key = match kind {
        SanctionType::Warn => "api.member_sanction_warn",
        SanctionType::Kick => "api.member_sanction_kick",
        SanctionType::Timeout => "api.member_sanction_timeout",
        SanctionType::TempBan => "api.member_sanction_temp_ban",
        SanctionType::Ban => "api.member_sanction_ban",
        SanctionType::Softban => "api.member_sanction_softban",
        SanctionType::Jail => return kind.db_value().into(),
    };
    t(key)
}

pub async fn reports(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let reports = report::Entity::find()
        .filter(report::Column::GuildId.eq(page.servers.data))
        .filter(report::Column::TargetId.eq(page.user_id))
        .filter(report::Column::CreatedAt.lt(page.before))
        .order_by_desc(report::Column::CreatedAt)
        .limit(page.size)
        .all(db)
        .await?;
    let events = reports.into_iter().map(|report| {
        let title = match report.status.as_str() {
            "PENDING" => "api.member_event_reported_pending",
            "RESOLVED" => "api.member_event_reported_resolved",
            _ => "api.member_event_reported_dismissed",
        };
        Event::new(
            MODERATION,
            "member.reported",
            format!("report:{}", report.id),
            report.created_at,
            t(title),
        )
        .described(shortened(Some(&report.reason)))
        .by(Actor::known(report.reporter_id, None))
        .linked(REPORTS_PAGE)
        .toned("warning")
    });
    Ok(events.collect())
}

/// What the timeline reads of an appeal.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "appeal::Entity")]
struct Appealed {
    id: String,
    status: BanAppealStatus,
    decided_by_user_id: Option<String>,
    decided_by_tag: Option<String>,
    decision_reason: Option<String>,
    decided_at: Option<NaiveDateTime>,
    created_at: NaiveDateTime,
}

pub async fn appeals(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let appeals = appeal::Entity::find()
        .filter(appeal::Column::GuildId.eq(page.servers.data))
        .filter(appeal::Column::UserId.eq(page.user_id))
        .filter(appeal::Column::CreatedAt.lt(page.before))
        .order_by_desc(appeal::Column::CreatedAt)
        .limit(page.size)
        .into_partial_model::<Appealed>()
        .all(db)
        .await?;

    let mut events = Vec::new();
    for appeal in appeals {
        events.push(
            Event::new(
                MODERATION,
                "appeal.created",
                format!("appeal:{}", appeal.id),
                appeal.created_at,
                t("api.member_event_appeal"),
            )
            .linked(APPEALS_PAGE)
            .toned("info"),
        );
        let Some(decided) = appeal.decided_at.filter(|decided| *decided < page.before) else {
            continue;
        };
        let (title, tone) = match appeal.status {
            BanAppealStatus::Accepted => ("api.member_event_appeal_accepted", "success"),
            BanAppealStatus::Denied | BanAppealStatus::DeniedPermanent => {
                ("api.member_event_appeal_denied", "neutral")
            }
            _ => ("api.member_event_appeal_decided", "neutral"),
        };
        events.push(
            Event::new(
                MODERATION,
                "appeal.decided",
                format!("appeal-decision:{}", appeal.id),
                decided,
                t(title),
            )
            .described(shortened(appeal.decision_reason.as_deref()))
            .by(Some(Actor {
                id: appeal.decided_by_user_id,
                name: appeal.decided_by_tag,
            }))
            .linked(APPEALS_PAGE)
            .toned(tone),
        );
    }
    Ok(events)
}

pub async fn linked_accounts(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let links = linked_account::Entity::find()
        .filter(linked_account::Column::GuildId.eq(page.servers.data))
        .filter(
            Condition::any()
                .add(linked_account::Column::User1Id.eq(page.user_id))
                .add(linked_account::Column::User2Id.eq(page.user_id)),
        )
        .filter(linked_account::Column::CreatedAt.lt(page.before))
        .order_by_desc(linked_account::Column::CreatedAt)
        .limit(page.size)
        .all(db)
        .await?;
    let events = links.into_iter().map(|link| {
        let other = if link.user1_id == page.user_id {
            link.user2_id
        } else {
            link.user1_id
        };
        let title = match link.kind {
            LinkedAccountType::Automatic => "api.member_event_alt_detected",
            LinkedAccountType::Manual => "api.member_event_linked_by_staff",
        };
        let is_rejected = matches!(link.status, LinkedAccountStatus::Rejected);
        Event::new(
            MODERATION,
            "account.linked",
            format!("linked:{}", link.id),
            link.created_at,
            t(title),
        )
        .described(shortened(link.reason.as_deref()))
        .linked(format!("/members/{other}"))
        .by(Actor::known(other, None))
        .toned(if is_rejected { "neutral" } else { "warning" })
    });
    Ok(events.collect())
}

pub async fn verifications(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let checks: Vec<(String, VerificationStatus, NaiveDateTime)> = verification::Entity::find()
        .select_only()
        .columns([
            verification::Column::Id,
            verification::Column::Status,
            verification::Column::CreatedAt,
        ])
        .filter(verification::Column::GuildId.eq(page.servers.own))
        .filter(verification::Column::UserId.eq(page.user_id))
        .filter(verification::Column::CreatedAt.lt(page.before))
        .order_by_desc(verification::Column::CreatedAt)
        .limit(page.size)
        .into_tuple()
        .all(db)
        .await?;
    let events = checks.into_iter().map(|(id, status, asked_at)| {
        let (title, tone) = match status {
            VerificationStatus::Verified => ("api.member_event_check_verified", "success"),
            VerificationStatus::Flagged => ("api.member_event_check_flagged", "danger"),
            VerificationStatus::Expired => ("api.member_event_check_expired", "info"),
            VerificationStatus::Pending => ("api.member_event_check_requested", "info"),
        };
        Event::new(
            MODERATION,
            "verification.requested",
            format!("verification:{id}"),
            asked_at,
            t(title),
        )
        .toned(tone)
    });
    Ok(events.collect())
}
