//! What the members ask: tickets, appeals, candidatures, suggestions.
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::{LONGEST_REASON, Queue, Waiting, first_of, severity_after};
use crate::tasks::{LONGEST_TITLE, Preview, Severity, Subject, first_filled, shortened};
use entities_community_life::suggestion;
use entities_kotbo_admin::{
    admin_permission_request as admin_request,
    admin_permission_request::AdminPermissionRequestStatus,
};
use entities_questionnaires::{
    recruitment_candidature as candidature, recruitment_candidature::CandidatureStatus,
};
use entities_sanctions::{ban_appeal as appeal, ban_appeal::BanAppealStatus};
use entities_support::ticket::{self, TicketStatus};
use sea_query::Order;

pub(super) async fn tickets_to_validate(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use ticket::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(TicketStatus::Pending));
    let found: Waiting<(String, String, String, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::Username,
            Column::Reason,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::TicketsPendingValidation,
        severity_after(1, oldest, now, Severity::Critical, Severity::Warning),
        "/tickets",
        oldest,
        |(id, username, reason, at)| {
            let reason = shortened(&reason, LONGEST_REASON);
            Preview::new(id, format!("{username} · {reason}"), Some(&at))
        },
    ))
}

pub(super) async fn tickets_unclaimed(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use ticket::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(TicketStatus::Open))
        .filter(Column::ClaimedById.is_null());
    let found: Waiting<(String, String, String, Option<String>, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::Username,
            Column::Reason,
            Column::TicketTypeLabel,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.4);
    Ok(found.task(
        Subject::TicketsUnclaimed,
        severity_after(1, oldest, now, Severity::Critical, Severity::Warning),
        "/tickets",
        oldest,
        |(id, username, reason, kind, at)| {
            let about = first_filled(&[kind.as_deref()]).unwrap_or(&reason);
            let about = shortened(about, LONGEST_REASON);
            Preview::new(id, format!("{username} · {about}"), Some(&at))
        },
    ))
}

/// An appeal asking for more waits for the member, until they answer.
pub(super) async fn ban_appeals(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use appeal::{Column, Entity};
    let answered = Condition::all()
        .add(Column::Status.eq(BanAppealStatus::NeedsInfo))
        .add(Column::InfoResponse.is_not_null());
    let queue = Entity::find().filter(Column::GuildId.eq(data_id)).filter(
        Condition::any()
            .add(Column::Status.eq(BanAppealStatus::Pending))
            .add(answered),
    );
    let found: Waiting<(String, String, Option<String>, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::UserId,
            Column::UserTag,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::BanAppealsPending,
        severity_after(7, oldest, now, Severity::Critical, Severity::Warning),
        "/security/sanctions/appeals",
        oldest,
        |(id, user_id, tag, at)| {
            let name = first_filled(&[tag.as_deref()]).unwrap_or(&user_id);
            Preview::new(id, name.to_string(), Some(&at))
        },
    ))
}

pub(super) async fn admin_requests(db: &ADb, guild_id: &str) -> Queue {
    use admin_request::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::Status.eq(AdminPermissionRequestStatus::Pending));
    type Row = (
        String,
        Option<String>,
        String,
        Option<String>,
        NaiveDateTime,
    );
    let found: Waiting<Row> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::RequestedByTag,
            Column::RequestedByUserId,
            Column::TargetRoleName,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.4);
    Ok(found.task(
        Subject::AdminRequestsPending,
        Severity::Critical,
        "/security/sanctions/admin-approval",
        oldest,
        |(id, tag, user_id, role, at)| {
            let author = first_filled(&[tag.as_deref()]).unwrap_or(&user_id);
            let role = first_filled(&[role.as_deref()])
                .map(|role| format!(" · {role}"))
                .unwrap_or_default();
            Preview::new(id, format!("{author}{role}"), Some(&at))
        },
    ))
}

pub(super) async fn candidatures(db: &ADb, data_id: &str, now: NaiveDateTime) -> Queue {
    use candidature::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(CandidatureStatus::Pending));
    let found: Waiting<(String, Option<String>, Option<String>, NaiveDateTime)> = first_of(
        db,
        queue,
        [
            Column::Id,
            Column::Username,
            Column::DiscordId,
            Column::CreatedAt,
        ],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.3);
    Ok(found.task(
        Subject::RecruitmentPending,
        severity_after(3, oldest, now, Severity::Warning, Severity::Info),
        "/recruitment",
        oldest,
        |(id, username, discord_id, at)| {
            let name = first_filled(&[username.as_deref(), discord_id.as_deref()]).unwrap_or("—");
            Preview::new(id, name.to_string(), Some(&at))
        },
    ))
}

pub(super) async fn suggestions(db: &ADb, data_id: &str) -> Queue {
    use suggestion::{Column, Entity};
    let queue = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq("PENDING"));
    let found: Waiting<(String, String, NaiveDateTime)> = first_of(
        db,
        queue,
        [Column::Id, Column::Content, Column::CreatedAt],
        (Column::CreatedAt, Order::Asc),
    )
    .await?;
    let oldest = found.first.first().map(|row| row.2);
    Ok(found.task(
        Subject::SuggestionsPending,
        Severity::Info,
        "/suggestions",
        oldest,
        |(id, content, at)| Preview::new(id, shortened(&content, LONGEST_TITLE), Some(&at)),
    ))
}
