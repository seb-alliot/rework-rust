//! The sanctions and the warnings of the member.
use runique::chrono::TimeDelta;
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Asterisk, Func};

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
    let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
    let active = Condition::all()
        .add(sanction::Column::Status.eq(SanctionStatus::Active))
        .add(sanction::Column::Kind.is_in(STILL_IN_FORCE));
    let warns = Condition::all()
        .add(sanction::Column::Kind.eq(SanctionType::Warn))
        .add(sanction::Column::CreatedAt.gte(now() - RECENT_WARNS));
    let sanctions = sanction::Entity::find()
        .select_only()
        .expr_as(count(active), "active")
        .expr_as(count(warns), "warns")
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::TargetUserId.eq(user_id))
        .filter(sanction::Column::ArchivedAt.is_null())
        .into_tuple::<(i64, i64)>()
        .one(db);
    let pending_reports = search!(
        report::Entity => GuildId eq data_id, TargetId eq user_id, Status eq PENDING
    )
    .count(db);
    let linked_accounts = search!(
        linked_account::Entity =>
        GuildId eq data_id,
        Status eq LinkedAccountStatus::Validated,
        or(User1Id eq user_id, User2Id eq user_id)
    )
    .count(db);
    let (sanctions, pending_reports, linked_accounts) =
        tokio::try_join!(sanctions, pending_reports, linked_accounts)?;
    let (active_sanctions, recent_warns) = sanctions.unwrap_or_default();
    Ok(Moderation {
        active_sanctions: active_sanctions.unsigned_abs(),
        recent_warns: recent_warns.unsigned_abs(),
        pending_reports,
        linked_accounts,
    })
}

/// How many times they joined the server.
pub(super) async fn joins(db: &ADb, guild_id: &str, user_id: &str) -> Result<u64, DbErr> {
    search!(arrival::Entity => GuildId eq guild_id, UserId eq user_id)
        .count(db)
        .await
}
