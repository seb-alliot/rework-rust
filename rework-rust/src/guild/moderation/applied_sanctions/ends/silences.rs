//! The silences: Discord takes twenty-eight days at the most, and the bot asks again for
//! the rest.
use runique::{
    chrono::TimeDelta,
    prelude::*,
    sea_orm::{PaginatorTrait, Select},
};

use super::{AT_ONCE, ended, given_on, server_of, settle};
use crate::{
    applied_sanctions::{LONGEST_TIMEOUT, Order, Person, Reach, on_discord, renewed_at},
    bot_texts::said,
};
use base_database::db::now;
use base_discord::{members::sanctions, server_content::server};
use base_web::response::Failure;
use entities_sanctions::sanction::{
    ActiveModel, Column, Entity, Model, SanctionStatus, SanctionType,
};
use guild_core::language;

pub(super) fn due() -> Select<Entity> {
    Entity::find()
        .filter(Column::Kind.eq(SanctionType::Timeout))
        .filter(Column::Status.eq(SanctionStatus::Active))
        .filter(Column::ExpiresAt.is_not_null())
        .filter(Column::NextActionAt.lte(now()))
}

pub(super) async fn renew(db: &ADb, servers: &[&str]) -> Result<(), DbErr> {
    let waiting = due()
        .filter(given_on(servers.iter().copied()))
        .order_by_asc(Column::NextActionAt)
        .limit(AT_ONCE)
        .all(db)
        .await?;
    for given in waiting {
        let became = go_on(db, &given).await;
        settle(db, &given, became, "Échec du renouvellement du timeout").await;
    }
    Ok(())
}

async fn go_on(db: &ADb, given: &Model) -> Result<ActiveModel, Failure> {
    let (guild_id, user_id) = (server_of(given), given.target_user_id.as_str());
    // Discord keeps one silence for a member, the last: this one ended with it.
    if is_replaced(db, given).await? {
        let note = "Remplacé par un timeout plus récent du même membre.";
        return Ok(ended(SanctionStatus::Resolved, note));
    }
    if server::ask_member(guild_id, user_id).await?.is_none() {
        let note = "Membre introuvable pour renouveler le timeout.";
        return Ok(ended(SanctionStatus::Failed, note));
    }
    let lang = language::spoken_on(db, guild_id).await;
    let left = left_of(given);
    if left <= TimeDelta::zero() {
        // Discord ends it by itself: refused, this changes nothing for the member.
        let why = said(lang, "y5_sanctionService_audit_timeout_expired", &[]);
        if let Err(error) = sanctions::time_out(guild_id, user_id, None, &why).await {
            tracing::warn!(%error, sanction = given.id, "timeout expiré non retiré");
        }
        let note = "Timeout expiré automatiquement.";
        return Ok(ended(SanctionStatus::Resolved, note));
    }

    let moderator_id = given.moderator_user_id.as_str();
    let moderator_tag = given.moderator_tag.as_deref().unwrap_or(moderator_id);
    let order = Order {
        guild_id,
        target: &Person::new(user_id, given.target_tag.as_deref().unwrap_or(user_id)),
        moderator: &Person::new(moderator_id, moderator_tag),
        reason: &given.reason,
        reason_on_discord: None,
        evidence_links: &[],
        reach: Reach::Member,
    };
    let until = now() + Ord::min(left, LONGEST_TIMEOUT);
    sanctions::time_out(guild_id, user_id, Some(until), &on_discord(order, lang)).await?;

    let left = left_of(given);
    let note = if left > LONGEST_TIMEOUT {
        "Timeout prolongé automatiquement."
    } else {
        "Dernière fenêtre de timeout en cours."
    };
    let next = renewed_at(now(), Ord::max(left, TimeDelta::seconds(1)));
    Ok(ActiveModel {
        next_action_at: Set(Some(next)),
        resolution_note: Set(Some(note.to_string())),
        updated_at: Set(now()),
        ..Default::default()
    })
}

fn left_of(given: &Model) -> TimeDelta {
    given
        .expires_at
        .map_or_else(TimeDelta::zero, |end| end - now())
}

/// Whether the member was silenced again on this server since, for longer or for less.
async fn is_replaced(db: &ADb, given: &Model) -> Result<bool, DbErr> {
    let later = search!(Entity =>
        GuildId eq given.guild_id.as_str(), TargetUserId eq given.target_user_id.as_str(),
        Kind eq SanctionType::Timeout, Status ne SanctionStatus::Failed,
        CreatedAt gt given.created_at)
    .into_select()
    .filter(given_on([server_of(given)]))
    .count(db)
    .await?;
    Ok(later > 0)
}
