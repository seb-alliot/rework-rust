//! The bans for a time.
use runique::{
    prelude::*,
    sea_orm::{Condition, PaginatorTrait, Select},
};

use super::{AT_ONCE, ended, given_on, server_of, settle};
use crate::bot_texts::said;
use base_database::db::now;
use base_discord::members::{bans, sanctions};
use base_web::response::Failure;
use entities_sanctions::sanction::{
    ActiveModel, Column, Entity, Model, SanctionStatus, SanctionType,
};
use guild_core::language;

pub(super) fn due() -> Select<Entity> {
    Entity::find()
        .filter(Column::Kind.eq(SanctionType::TempBan))
        .filter(Column::Status.eq(SanctionStatus::Active))
        .filter(Column::ExpiresAt.lte(now()))
}

pub(super) async fn lift(db: &ADb, servers: &[&str]) -> Result<(), DbErr> {
    let waiting = due()
        .filter(given_on(servers.iter().copied()))
        .order_by_asc(Column::ExpiresAt)
        .limit(AT_ONCE)
        .all(db)
        .await?;
    for given in waiting {
        let became = let_back(db, &given).await;
        settle(db, &given, became, "Échec de levée du tempban").await;
    }
    Ok(())
}

async fn let_back(db: &ADb, given: &Model) -> Result<ActiveModel, Failure> {
    if is_covered(db, given).await? {
        let note =
            "Tempban expiré non levé : un bannissement plus récent ou plus long couvre ce membre.";
        return Ok(ended(SanctionStatus::Resolved, note));
    }
    let (guild_id, user_id) = (server_of(given), given.target_user_id.as_str());
    let lang = language::spoken_on(db, guild_id).await;
    let why = said(lang, "y5_sanctionService_audit_tempban_expired", &[]);
    // Somebody may have let them back already.
    if bans::of(guild_id, user_id).await?.is_some() {
        sanctions::unban(guild_id, user_id, &why).await?;
    }
    let note = "Tempban expiré et levé automatiquement.";
    Ok(ended(SanctionStatus::Resolved, note))
}

/// Whether the member is banned on this server by another sanction: for good since, or
/// for longer.
async fn is_covered(db: &ADb, given: &Model) -> Result<bool, DbErr> {
    let for_good = Condition::all()
        .add(Column::Kind.eq(SanctionType::Ban))
        .add(Column::CreatedAt.gt(given.created_at));
    let for_longer = Condition::all()
        .add(Column::Kind.eq(SanctionType::TempBan))
        .add(Column::Status.eq(SanctionStatus::Active))
        .add(Column::ExpiresAt.gt(given.expires_at));
    let covering = search!(Entity =>
        GuildId eq given.guild_id.as_str(), TargetUserId eq given.target_user_id.as_str())
    .into_select()
    .filter(given_on([server_of(given)]))
    .filter(Condition::any().add(for_good).add(for_longer))
    .count(db)
    .await?;
    Ok(covering > 0)
}
