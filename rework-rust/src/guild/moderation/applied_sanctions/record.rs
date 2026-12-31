//! A sanction in the member's record, with its line in the journal, the counts of the
//! day and the member's name.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::{ConnectionTrait, TransactionTrait};
use sea_query::OnConflict;

use super::{Deed, Order, Reach, renewed_at};
use base_bot::told::{
    business_events::{BusinessEvent, announce},
    live_updates::{self, tell_pages},
};
use base_database::{data_server::data_server, db::now};
use entities_measures::guild_daily_stat as stat;
use entities_sanctions::sanction::{
    ActiveModel, Column, Entity, Model, SanctionStatus, SanctionType,
};
use entities_servers::member_profile as profile;
use entities_settings::dashboard_audit_log as log;

/// The same sanction given again this soon is a double click.
const GIVEN_TWICE_WITHIN: TimeDelta = TimeDelta::seconds(30);
const HEAVIEST_WARN: i32 = 3;

pub(super) fn kind_of(deed: Deed) -> SanctionType {
    match deed {
        Deed::Warn { .. } => SanctionType::Warn,
        Deed::Kick => SanctionType::Kick,
        Deed::Ban { lasts: None, .. } => SanctionType::Ban,
        Deed::Ban { lasts: Some(_), .. } => SanctionType::TempBan,
        Deed::Softban { .. } => SanctionType::Softban,
        Deed::TimeOut { .. } => SanctionType::Timeout,
        Deed::Jail { .. } => SanctionType::Jail,
    }
}

pub(super) async fn just_given(
    db: &ADb,
    data_id: &str,
    order: Order<'_>,
    kind: &SanctionType,
) -> Result<Option<Model>, DbErr> {
    search!(Entity =>
        GuildId eq data_id, Kind eq kind.clone(),
        TargetUserId eq order.target.id.as_str(),
        ModeratorUserId eq order.moderator.id.as_str(),
        CreatedAt gte now() - GIVEN_TWICE_WITHIN, desc CreatedAt)
    .first(db)
    .await
}

/// Writes the sanction, then the journal, the counts and the name of the member, and
/// tells the bot and the pages. Only the sanction itself can fail it.
pub(super) async fn write(
    db: &ADb,
    data_id: &str,
    order: Order<'_>,
    deed: Deed,
) -> Result<Model, DbErr> {
    let at = now();
    let transaction = db.begin().await?;
    // The last one wins: the end of an earlier one must not free the member.
    match deed {
        Deed::Ban { .. } => {
            let why = "Clôturé par un nouveau bannissement du même membre.";
            close_former(&transaction, data_id, order, SanctionType::TempBan, why).await?;
        }
        Deed::Jail { .. } => {
            let why = "Remplacée par une nouvelle quarantaine.";
            close_former(&transaction, data_id, order, SanctionType::Jail, why).await?;
        }
        _ => {}
    }
    let given = as_row(data_id, order, deed, at)
        .insert(&transaction)
        .await?;
    if matches!(deed, Deed::Jail { .. }) {
        super::jail::attach(&transaction, data_id, &order.target.id, &given.id).await?;
    }
    transaction.commit().await?;

    let guild_id = order.guild_id;
    announce(guild_id, &applied(&given));
    tell_pages(guild_id, live_updates::SANCTIONS);
    let is_counted = !matches!(deed, Deed::Jail { .. });
    let (noted, counted, named) = tokio::join!(
        note(db, order, deed),
        async {
            if is_counted {
                count(db, guild_id, &given.kind).await?;
            }
            Ok(())
        },
        name_target(db, order),
    );
    let after = [
        ("journal", noted),
        ("compteurs", counted),
        ("profil", named),
    ];
    for (what, written) in after {
        if let Err(error) = written {
            tracing::warn!(%error, guild_id, what, "suite d'une sanction non écrite");
        }
    }
    tell_pages(guild_id, live_updates::AUDIT_LOGS);
    Ok(given)
}

pub(super) fn as_row(
    data_id: &str,
    order: Order<'_>,
    deed: Deed,
    at: NaiveDateTime,
) -> ActiveModel {
    let lasts = match deed {
        Deed::Ban { lasts, .. } | Deed::Jail { lasts, .. } => lasts,
        Deed::TimeOut { lasts } => Some(lasts),
        _ => None,
    };
    let expires_at = lasts.map(|lasts| at + lasts);
    let next_action_at = match deed {
        Deed::Ban { .. } => expires_at,
        Deed::TimeOut { lasts } => Some(renewed_at(at, lasts)),
        // The bot frees the member from the row of the quarantine itself.
        _ => None,
    };
    let runs = matches!(deed, Deed::TimeOut { .. } | Deed::Jail { .. })
        || matches!(deed, Deed::Ban { lasts: Some(_), .. });
    let note = match deed {
        Deed::Warn { .. } => "Avertissement enregistré.",
        Deed::Kick => "Exclusion exécutée.",
        Deed::Ban { lasts: Some(_), .. } => "Bannissement temporaire actif.",
        Deed::Ban { .. } => "Bannissement définitif exécuté.",
        Deed::Softban { .. } => "Softban exécuté (ban puis déban immédiat).",
        Deed::TimeOut { .. } => "Timeout actif.",
        Deed::Jail { lasts: Some(_), .. } => "Quarantaine active.",
        Deed::Jail { .. } => "Quarantaine permanente.",
    };
    let weight = match deed {
        Deed::Warn { weight } => weight.unwrap_or(1).clamp(0, HEAVIEST_WARN),
        _ => 1,
    };
    let group_id = match order.reach {
        Reach::Copy { group_id } => group_id.map(str::to_string),
        _ => None,
    };
    ActiveModel {
        guild_id: Set(data_id.to_string()),
        origin_guild_id: Set(Some(order.guild_id.to_string())),
        kind: Set(kind_of(deed)),
        status: Set(if runs {
            SanctionStatus::Active
        } else {
            SanctionStatus::Resolved
        }),
        target_user_id: Set(order.target.id.clone()),
        target_tag: Set(Some(order.target.tag.clone())),
        moderator_user_id: Set(order.moderator.id.clone()),
        moderator_tag: Set(Some(order.moderator.tag.clone())),
        reason: Set(order.reason.to_string()),
        weight: Set(weight),
        group_id: Set(group_id),
        duration_seconds: Set(lasts.map(seconds)),
        expires_at: Set(expires_at),
        next_action_at: Set(next_action_at),
        resolved_at: Set((!runs).then_some(at)),
        resolution_note: Set(Some(note.to_string())),
        ..Default::default()
    }
}

fn seconds(lasts: TimeDelta) -> i32 {
    i32::try_from(lasts.num_seconds()).unwrap_or(i32::MAX)
}

async fn close_former<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    order: Order<'_>,
    kind: SanctionType,
    why: &str,
) -> Result<(), DbErr> {
    let closed = ActiveModel {
        status: Set(SanctionStatus::Resolved),
        resolved_at: Set(Some(now())),
        next_action_at: Set(None),
        resolution_note: Set(Some(why.to_string())),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(closed)
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::TargetUserId.eq(order.target.id.as_str()))
        .filter(Column::Kind.eq(kind))
        .filter(Column::Status.eq(SanctionStatus::Active))
        .exec(db)
        .await?;
    Ok(())
}

pub(super) fn applied(given: &Model) -> BusinessEvent {
    BusinessEvent::SanctionApplied {
        target_id: given.target_user_id.clone(),
        target_tag: given.target_tag.clone().unwrap_or_default(),
        moderator_id: given.moderator_user_id.clone(),
        moderator_tag: given.moderator_tag.clone().unwrap_or_default(),
        kind: given.kind.db_value(),
        reason: Some(given.reason.clone()),
        duration: given.duration_seconds.map(i64::from),
        sanction_id: Some(given.id.clone()),
    }
}

/// The journal of the server keeps a sanction under what happens on Discord.
async fn note(db: &ADb, order: Order<'_>, deed: Deed) -> Result<(), DbErr> {
    let (action, kind) = match deed {
        Deed::Warn { .. } => ("Sanction - Avertissement", "Avertissement"),
        Deed::Kick => ("Sanction - Expulsion", "Expulsion"),
        Deed::Ban { lasts: Some(_), .. } => (
            "Sanction - Bannissement temporaire",
            "Bannissement temporaire",
        ),
        Deed::Ban { .. } => (
            "Sanction - Bannissement définitif",
            "Bannissement définitif",
        ),
        Deed::Softban { .. } => ("Sanction - Softban", "Softban"),
        Deed::TimeOut { .. } => ("Sanction - Exclusion temporaire", "Exclusion temporaire"),
        Deed::Jail { .. } => ("Sanction - Quarantaine (Jail)", "Jail"),
    };
    let lasts = match deed {
        Deed::Ban {
            lasts: Some(lasts), ..
        }
        | Deed::Jail {
            lasts: Some(lasts), ..
        }
        | Deed::TimeOut { lasts } => format!(" | Durée: {}s", lasts.num_seconds()),
        Deed::Jail { .. } => " | Durée: permanente".to_string(),
        _ => String::new(),
    };
    let target = order.target.named();
    let details = format!(
        "Type: {kind}{lasts} | Cible: {target} | Modérateur: {} | Raison: {}",
        order.moderator.tag, order.reason
    );
    log::ActiveModel {
        guild_id: Set(order.guild_id.to_string()),
        user: Set(order.moderator.named()),
        action: Set(action.to_string()),
        context: Set(target),
        module: Set("Modération".to_string()),
        event_type: Set("Discord".to_string()),
        details: Set(details),
        ..Default::default()
    }
    .insert(db)
    .await?;
    Ok(())
}

/// Adds it to the counts of the day, which the bot writes in its own time zone.
pub(super) async fn count(db: &ADb, guild_id: &str, kind: &SanctionType) -> Result<(), DbErr> {
    use sea_query::ExprTrait;

    let own = match kind {
        SanctionType::Warn => Some(stat::Column::WarnsCount),
        SanctionType::Kick => Some(stat::Column::KicksCount),
        SanctionType::Timeout => Some(stat::Column::TimeoutsCount),
        SanctionType::Ban | SanctionType::TempBan | SanctionType::Softban => {
            Some(stat::Column::BansCount)
        }
        SanctionType::Jail => None,
    };
    let is = |column: stat::Column| i32::from(own.is_some_and(|own| own as i32 == column as i32));
    let first = stat::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        date_key: Set(runique::chrono::Local::now().format("%Y-%m-%d").to_string()),
        sanctions_count: Set(1),
        warns_count: Set(is(stat::Column::WarnsCount)),
        kicks_count: Set(is(stat::Column::KicksCount)),
        timeouts_count: Set(is(stat::Column::TimeoutsCount)),
        bans_count: Set(is(stat::Column::BansCount)),
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut already_there = OnConflict::columns([stat::Column::GuildId, stat::Column::DateKey]);
    already_there.update_column(stat::Column::UpdatedAt);
    for column in [Some(stat::Column::SanctionsCount), own]
        .into_iter()
        .flatten()
    {
        already_there.value(column, Expr::col((stat::Entity, column)).add(1));
    }
    stat::Entity::insert(first)
        .on_conflict(already_there)
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// The name is all that is known of the account here: a new profile takes its user
/// name from it, the oldest tags still ending with `#0000`.
async fn name_target(db: &ADb, order: Order<'_>) -> Result<(), DbErr> {
    let data_id = data_server(db, order.guild_id).await;
    let tag = order.target.tag.as_str();
    let username = tag.split('#').next().filter(|name| !name.is_empty());
    let named = profile::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id),
        user_id: Set(order.target.id.clone()),
        user_tag: Set(Some(tag.to_string())),
        username: Set(username.map(str::to_string)),
        last_seen_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    let changed = [
        profile::Column::UserTag,
        profile::Column::LastSeenAt,
        profile::Column::UpdatedAt,
    ];
    let key = [profile::Column::GuildId, profile::Column::UserId];
    profile::Entity::insert(named)
        .on_conflict(OnConflict::columns(key).update_columns(changed).to_owned())
        .exec_without_returning(db)
        .await?;
    Ok(())
}
