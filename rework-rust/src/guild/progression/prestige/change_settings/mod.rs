//! `PATCH /ranked/config`: saves the settings of the ranking. A new ladder
//! spreads the members over its tiers at once, and the roles tied to a tier
//! that only changed its key follow it. The members' own roles follow at
//! their next points: moving thousands of them isn't what a slider is for.
mod answers;

pub(super) use answers::settings_as_json;
pub use answers::{ListedRole, SavedSettings, ShownSettings};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{ActiveValue, ConnectionTrait, DatabaseTransaction, TransactionTrait},
};
use sea_query::{CaseStatement, ExprTrait};

use super::{
    Doing, PRESTIGE, enter,
    ladder::{self, Curve, Tier},
};
use crate::formulaires::RankingSettings;
use base_database::db::{create_or_change, now, set_if_present};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_progression::{
    ranked_config::{ActiveModel, Column, Entity, Model},
    ranked_member as ranked, ranked_tier_role as tier_role,
};
use guild_core::{
    access::{InGuild, Own},
    modules::switch,
    network::data_server_of,
};

/// `PATCH`: `enabled` turns the module on or off with the settings.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let saved = apply_all(&engine, &member.guild_id, &sent).await?;
    Ok(Json(saved).into_response())
}

/// Saves the settings `sent` holds, and turns the module on or off when it says so.
pub async fn apply_all(
    engine: &AEngine,
    guild_id: &str,
    sent: &Value,
) -> Result<SavedSettings, Failure> {
    let saved = save(engine, guild_id, sent).await?;
    // Its answer doesn't matter: the settings are saved, and the module page tells
    // why one can't be turned on.
    if let Some(is_on) = sent.get("enabled").and_then(Value::as_bool) {
        let switched = switch::change(engine, guild_id, PRESTIGE, is_on).await;
        if switched.is_err() {
            tracing::warn!(guild_id, "module prestige non basculé avec ses réglages");
        }
    }
    Ok(saved)
}

/// Saves the settings `sent` holds, for the page, which has no switch for the module.
pub async fn apply(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<SavedSettings, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    save(engine, &member.guild_id, sent).await
}

/// What is left out of `sent` stays as it was.
async fn save(engine: &AEngine, guild_id: &str, sent: &Value) -> Result<SavedSettings, Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, Entity).await;
    let transaction = db.begin().await?;
    let written = write(&transaction, guild_id, &data_id, sent).await?;
    transaction.commit().await?;

    forget_ranking(engine, guild_id, &data_id).await;
    let roles = listed_roles(db, guild_id).await?;
    Ok(SavedSettings {
        config: settings_as_json(written.settings),
        ladder: written.ladder.into(),
        retiered: written.retiered,
        tier_roles: roles,
    })
}

/// The settings once written, and how many members changed tier.
pub(super) struct Written {
    settings: Model,
    ladder: Vec<Tier>,
    retiered: u64,
}

/// Writes what `sent` holds, inside the transaction of its caller, which then
/// calls [`forget_ranking`].
pub(super) async fn write(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    data_id: &str,
    sent: &Value,
) -> Result<Written, DbErr> {
    // Locked: the members are spread from the ladder read here.
    let current = Entity::find_by_id(data_id)
        .lock_exclusive()
        .one(transaction)
        .await?;
    let before = ladder::in_force(current.as_ref());
    let mut changes = changes_in(sent);
    changes.enabled = set_if_present(sent.get("enabled").and_then(Value::as_bool));
    if let Some(curve) = curve_in(&changes, current.as_ref()) {
        changes.ladder = Set(Some(json!(ladder::generated(&curve))));
    }
    changes.guild_id = Set(data_id.to_string());

    let saved = create_or_change(transaction, changes, &[Column::GuildId]).await?;
    let after = ladder::in_force(Some(&saved)).into_owned();
    let mut retiered = 0;
    if before.as_ref() != after.as_slice() {
        retiered = spread(transaction, data_id, &after).await?;
        move_roles(transaction, guild_id, &before, &after).await?;
    }
    Ok(Written {
        settings: saved,
        ladder: after,
        retiered,
    })
}

pub(super) async fn forget_ranking(engine: &AEngine, guild_id: &str, data_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    if data_id != guild_id {
        forget_server_at_once(engine, data_id).await;
    }
}

/// The settings `sent`, with the ladder set tier by tier when it names one.
fn changes_in(sent: &Value) -> ActiveModel {
    let mut changes = RankingSettings::read(sent);
    if let Some(ladder) = sent.get("ladder") {
        changes.ladder = Set((!ladder.is_null()).then(|| json!(ladder::normalised(Some(ladder)))));
    }
    changes
}

/// The curve to draw the ladder from again, `None` when the change doesn't
/// touch it. A ladder sent with it wins: it was retouched tier by tier.
fn curve_in(changes: &ActiveModel, current: Option<&Model>) -> Option<Curve> {
    let is_touched = changes.ladder_tier_count.is_set()
        || changes.ladder_base_rp.is_set()
        || changes.ladder_exponent.is_set()
        || changes.ladder_divisions.is_set();
    if !is_touched || changes.ladder.is_set() {
        return None;
    }
    // What is left out takes its usual value in the generator.
    let mut curve = current.map_or_else(Curve::default, |current| Curve {
        tier_count: Some(current.ladder_tier_count.into()),
        base_rp: Some(current.ladder_base_rp.into()),
        exponent: Some(current.ladder_exponent),
        divisions: Some(current.ladder_divisions.into()),
    });
    if let ActiveValue::Set(count) = changes.ladder_tier_count {
        curve.tier_count = Some(count.into());
    }
    if let ActiveValue::Set(base) = changes.ladder_base_rp {
        curve.base_rp = Some(base.into());
    }
    if let ActiveValue::Set(exponent) = changes.ladder_exponent {
        curve.exponent = Some(exponent);
    }
    if let ActiveValue::Set(divisions) = changes.ladder_divisions {
        curve.divisions = Some(divisions.into());
    }
    Some(curve)
}

/// The tiers one statement writes: a statement only takes so many values.
const TIERS_AT_ONCE: usize = 1000;

/// Writes on each member the tier their points give them, in one statement for a
/// usual ladder. Gives how many changed.
pub(super) async fn spread<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    tiers: &[Tier],
) -> Result<u64, DbErr> {
    let mut changed = 0;
    for (index, batch) in tiers.chunks(TIERS_AT_ONCE).enumerate() {
        let Some(last) = batch.last() else {
            continue;
        };
        // Each tier stops where the next one starts.
        let key = batch
            .windows(2)
            .fold(CaseStatement::new(), |keys, pair| {
                keys.case(ranked::Column::Rp.lt(pair[1].min_rp), pair[0].key.as_str())
            })
            .finally(last.key.as_str());
        let mut within = ranked::Entity::update_many()
            .set(ranked::ActiveModel {
                updated_at: Set(now()),
                ..Default::default()
            })
            .col_expr(ranked::Column::TierKey, key.clone().into())
            .filter(ranked::Column::GuildId.eq(data_id))
            .filter(ExprTrait::ne(Expr::col(ranked::Column::TierKey), key));
        if index > 0 {
            within = within.filter(ranked::Column::Rp.gte(batch[0].min_rp));
        }
        if let Some(next) = tiers.get((index + 1) * TIERS_AT_ONCE) {
            within = within.filter(ranked::Column::Rp.lt(next.min_rp));
        }
        changed += within.exec(db).await?.rows_affected;
    }
    Ok(changed)
}

/// The role tied to each tier, as `(tier, role)`.
pub(super) async fn tied_roles<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
) -> Result<Vec<(String, String)>, DbErr> {
    search!(tier_role::Entity => GuildId eq guild_id, asc Id)
        .into_select()
        .select_only()
        .columns([tier_role::Column::TierKey, tier_role::Column::RoleId])
        .into_tuple()
        .all(db)
        .await
}

/// The same, as the page reads it.
pub(super) async fn listed_roles(db: &ADb, guild_id: &str) -> Result<Vec<ListedRole>, DbErr> {
    let roles = tied_roles(db, guild_id).await?.into_iter();
    let roles = roles.map(|(tier_key, role_id)| ListedRole { tier_key, role_id });
    Ok(roles.collect())
}

/// Ties the roles of the tiers that are gone to the first free tier of the
/// same family, from the lowest up. A role without one stays where it was.
async fn move_roles<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    before: &[Tier],
    after: &[Tier],
) -> Result<(), DbErr> {
    let roles = tied_roles(db, guild_id).await?;
    let is_kept = |key: &str| after.iter().any(|tier| tier.key == key);
    let mut taken: Vec<&str> = roles
        .iter()
        .map(|(key, _)| key.as_str())
        .filter(|key| is_kept(key))
        .collect();
    let mut moves: Vec<(&str, &str)> = Vec::new();
    // `before` goes from the lowest tier up.
    for gone in before.iter().filter(|tier| !is_kept(&tier.key)) {
        if !roles.iter().any(|(key, _)| *key == gone.key) {
            continue;
        }
        let free = after
            .iter()
            .find(|tier| tier.tier == gone.tier && !taken.contains(&tier.key.as_str()));
        let Some(free) = free else {
            continue;
        };
        taken.push(&free.key);
        moves.push((&gone.key, &free.key));
    }
    if moves.is_empty() {
        return Ok(());
    }
    // No role moves to a key another one leaves: the order doesn't matter.
    let new_key = moves
        .iter()
        .fold(CaseStatement::new(), |keys, (gone, free)| {
            keys.case(tier_role::Column::TierKey.eq(*gone), *free)
        })
        .finally(Expr::col(tier_role::Column::TierKey));
    tier_role::Entity::update_many()
        .col_expr(tier_role::Column::TierKey, new_key.into())
        .filter(tier_role::Column::GuildId.eq(guild_id))
        .filter(tier_role::Column::TierKey.is_in(moves.iter().map(|(gone, _)| *gone)))
        .exec(db)
        .await?;
    Ok(())
}
