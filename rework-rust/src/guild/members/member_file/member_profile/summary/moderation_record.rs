//! The sanctions and the warnings of the member.
use chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use super::PENDING;
use base_database::db::now;
use entities_measures::member_invite as arrival;
use entities_protection::member_report as report;
use entities_sanctions::{
    linked_account::{self, LinkedAccountStatus},
    sanction::{self, SanctionStatus, SanctionType},
};

/// How long a warning stays a recent one.
pub(crate) const RECENT_WARNS: TimeDelta = TimeDelta::days(30);

/// What lasts until it is lifted.
pub(crate) const STILL_IN_FORCE: [SanctionType; 3] = [
    SanctionType::Timeout,
    SanctionType::TempBan,
    SanctionType::Ban,
];

#[derive(Clone, Copy, Default)]
pub(super) struct Moderation {
    pub(super) active_sanctions: u64,
    pub(super) recent_warns: u64,
    pub(super) pending_reports: u64,
    pub(super) linked_accounts: u64,
}

pub(super) async fn moderation(
    db: &ADb,
    data_id: &str,
    user_id: &str,
) -> Result<Moderation, DbErr> {
    let in_force = || {
        sanction::Entity::find()
            .filter(sanction::Column::GuildId.eq(data_id))
            .filter(sanction::Column::TargetUserId.eq(user_id))
            .filter(sanction::Column::ArchivedAt.is_null())
    };
    let active_sanctions = in_force()
        .filter(sanction::Column::Status.eq(SanctionStatus::Active))
        .filter(sanction::Column::Kind.is_in(STILL_IN_FORCE))
        .count(db);
    let recent_warns = in_force()
        .filter(sanction::Column::Kind.eq(SanctionType::Warn))
        .filter(sanction::Column::CreatedAt.gte(now() - RECENT_WARNS))
        .count(db);
    let pending_reports = report::Entity::find()
        .filter(report::Column::GuildId.eq(data_id))
        .filter(report::Column::TargetId.eq(user_id))
        .filter(report::Column::Status.eq(PENDING))
        .count(db);
    let linked_accounts = linked_account::Entity::find()
        .filter(linked_account::Column::GuildId.eq(data_id))
        .filter(linked_account::Column::Status.eq(LinkedAccountStatus::Validated))
        .filter(
            Condition::any()
                .add(linked_account::Column::User1Id.eq(user_id))
                .add(linked_account::Column::User2Id.eq(user_id)),
        )
        .count(db);
    let (active_sanctions, recent_warns, pending_reports, linked_accounts) = tokio::try_join!(
        active_sanctions,
        recent_warns,
        pending_reports,
        linked_accounts
    )?;
    Ok(Moderation {
        active_sanctions,
        recent_warns,
        pending_reports,
        linked_accounts,
    })
}

/// How many times they joined the server.
pub(super) async fn joins(db: &ADb, guild_id: &str, user_id: &str) -> Result<u64, DbErr> {
    arrival::Entity::find()
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::UserId.eq(user_id))
        .count(db)
        .await
}
