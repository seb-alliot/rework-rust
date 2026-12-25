//! `PATCH /ranked/config`: saves the settings of the ranking. A new ladder
//! spreads the members over its tiers at once, and the roles tied to a tier
//! that only changed its key follow it. The members' own roles follow at
//! their next points: moving thousands of them isn't what a slider is for.
mod answers;

pub use answers::{ListedRole, SavedSettings, ShownSettings};
use runique::prelude::serde_json::{Value, json};
use runique::{
    axum::{
        body::{Body, to_bytes},
        http,
    },
    prelude::*,
};
use sea_orm::{ActiveValue, ConnectionTrait, TransactionTrait};

use super::{
    Doing, enter,
    ladder::{self, Tier},
};
use crate::formulaires::RankingSettings;
use base::{
    bot::relay::forward_to_bot,
    cache::{self, shared_with_bot::forget_server_at_once},
    common::{
        database::db::{create_or_change, now},
        web::response::Failure,
        writing::format::iso_date,
    },
};
use entities_progression::{
    ranked_config::{ActiveModel, Column, Model},
    ranked_member as ranked, ranked_tier_role as tier_role,
};
use guild_core::{
    access::{InGuild, Own},
    network::data_server,
};

/// The largest settings read: a ladder of a few dozen tiers.
const LARGEST_BODY: usize = 256 * 1024;

pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;

    let (parts, body) = request.into_parts();
    let Ok(body) = to_bytes(body, LARGEST_BODY).await else {
        return Ok(StatusCode::PAYLOAD_TOO_LARGE.into_response());
    };
    // Read whatever the content type, as the bot does; nothing sent is `{}`.
    let sent: Value = if body.trim_ascii().is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&body)?
    };
    // Turning the ranking on or off is turning its module: the bot's.
    if sent.get("enabled").is_some_and(Value::is_boolean) {
        let request = http::Request::from_parts(parts, Body::from(body));
        return Ok(forward_to_bot(request).await);
    }

    Ok(Json(save(&engine, &member, &sent).await?).into_response())
}

/// Saves the settings `sent` holds, for the page: never `enabled`, which is the
/// module's.
pub async fn apply(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<SavedSettings, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    save(engine, member, sent).await
}

/// What is left out of `sent` stays as it was.
async fn save(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<SavedSettings, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    let data_id = data_server(db, guild_id).await;
    let current = cache::ranked::settings(db, &data_id).await?;
    let before = ladder::in_force(current.as_ref());
    let mut changes = changes_in(sent);
    if let Some(curve) = curve_in(&changes, current.as_ref()) {
        let tiers: Vec<Value> = ladder::generated(Some(&curve))
            .iter()
            .map(Tier::shown)
            .collect();
        changes.ladder = Set(Some(tiers.into()));
    }
    changes.guild_id = Set(data_id.clone());

    let transaction = db.begin().await?;
    let saved = create_or_change(&transaction, changes, &[Column::GuildId]).await?;
    let after = ladder::in_force(Some(&saved));
    let shown_ladder = |tiers: &[Tier]| -> Vec<Value> { tiers.iter().map(Tier::shown).collect() };
    let mut retiered = 0;
    if shown_ladder(&before) != shown_ladder(&after) {
        retiered = spread(&transaction, &data_id, &after).await?;
        move_roles(&transaction, guild_id, &before, &after).await?;
    }
    transaction.commit().await?;

    forget_server_at_once(engine, guild_id).await;
    if data_id != guild_id {
        forget_server_at_once(engine, &data_id).await;
    }
    let roles: Vec<_> = tied_roles(db, guild_id)
        .await?
        .iter()
        .map(|(tier_key, role_id)| ListedRole {
            tier_key: tier_key.to_string(),
            role_id: role_id.to_string(),
        })
        .collect();
    Ok(SavedSettings {
        config: settings_as_json(&saved),
        ladder: shown_ladder(&after),
        retiered,
        tier_roles: roles,
    })
}

/// The settings `sent`, with the ladder set tier by tier when it names one.
fn changes_in(sent: &Value) -> ActiveModel {
    let mut changes = RankingSettings::read(sent);
    if let Some(ladder) = sent.get("ladder") {
        changes.ladder = Set((!ladder.is_null()).then(|| {
            let tiers = ladder::normalised(Some(ladder));
            tiers.iter().map(Tier::shown).collect()
        }));
    }
    changes
}

/// The curve to draw the ladder from again, `None` when the change doesn't
/// touch it. A ladder sent with it wins: it was retouched tier by tier.
fn curve_in(changes: &ActiveModel, current: Option<&Model>) -> Option<Value> {
    let is_touched = changes.ladder_tier_count.is_set()
        || changes.ladder_base_rp.is_set()
        || changes.ladder_exponent.is_set()
        || changes.ladder_divisions.is_set();
    if !is_touched || changes.ladder.is_set() {
        return None;
    }
    let mut curve = json!({});
    if let Some(current) = current {
        curve = json!({
            "tierCount": current.ladder_tier_count,
            "baseRp": current.ladder_base_rp,
            "exponent": current.ladder_exponent,
            "divisions": current.ladder_divisions,
        });
    }
    // What is left out takes its usual value in the generator.
    if let ActiveValue::Set(count) = changes.ladder_tier_count {
        curve["tierCount"] = count.into();
    }
    if let ActiveValue::Set(base) = changes.ladder_base_rp {
        curve["baseRp"] = base.into();
    }
    if let ActiveValue::Set(exponent) = changes.ladder_exponent {
        curve["exponent"] = exponent.into();
    }
    if let ActiveValue::Set(divisions) = changes.ladder_divisions {
        curve["divisions"] = divisions.into();
    }
    Some(curve)
}

/// Writes on each member the tier their points give them, one statement for a
/// tier. Gives how many changed.
async fn spread<C: ConnectionTrait>(db: &C, data_id: &str, tiers: &[Tier]) -> Result<u64, DbErr> {
    let mut changed = 0;
    for (index, tier) in tiers.iter().enumerate() {
        let mut within = ranked::Entity::update_many()
            .set(ranked::ActiveModel {
                tier_key: Set(tier.key.clone()),
                updated_at: Set(now()),
                ..Default::default()
            })
            .filter(ranked::Column::GuildId.eq(data_id))
            .filter(ranked::Column::TierKey.ne(tier.key.as_str()));
        if index > 0 {
            within = within.filter(ranked::Column::Rp.gte(tier.min_rp));
        }
        if let Some(next) = tiers.get(index + 1) {
            within = within.filter(ranked::Column::Rp.lt(next.min_rp));
        }
        changed += within.exec(db).await?.rows_affected;
    }
    Ok(changed)
}

/// The role tied to each tier, as `(tier, role)`.
async fn tied_roles<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
) -> Result<Vec<(String, String)>, DbErr> {
    tier_role::Entity::find()
        .select_only()
        .columns([tier_role::Column::TierKey, tier_role::Column::RoleId])
        .filter(tier_role::Column::GuildId.eq(guild_id))
        .order_by_asc(tier_role::Column::Id)
        .into_tuple()
        .all(db)
        .await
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
        tier_role::Entity::update_many()
            .set(tier_role::ActiveModel {
                tier_key: Set(free.key.clone()),
                ..Default::default()
            })
            .filter(tier_role::Column::GuildId.eq(guild_id))
            .filter(tier_role::Column::TierKey.eq(gone.key.as_str()))
            .exec(db)
            .await?;
    }
    Ok(())
}

fn settings_as_json(settings: &Model) -> ShownSettings {
    ShownSettings {
        guild_id: settings.guild_id.clone(),
        enabled: settings.enabled,
        rp_per_xp: settings.rp_per_xp,
        reaction_rp: settings.reaction_rp,
        reaction_daily_cap: settings.reaction_daily_cap,
        daily_rp_cap: settings.daily_rp_cap,
        streak_enabled: settings.streak_enabled,
        streak_bonus_per_day: settings.streak_bonus_per_day,
        streak_max_bonus: settings.streak_max_bonus,
        streak_grace_days: settings.streak_grace_days,
        streak_weekly_freezes: settings.streak_weekly_freezes,
        streak_max_freezes: settings.streak_max_freezes,
        decay_enabled: settings.decay_enabled,
        decay_grace_days: settings.decay_grace_days,
        decay_rp_per_day: settings.decay_rp_per_day,
        decay_percent_per_day: settings.decay_percent_per_day,
        decay_floor_tier_key: settings.decay_floor_tier_key.clone(),
        ladder: settings.ladder.clone(),
        ladder_tier_count: settings.ladder_tier_count,
        ladder_base_rp: settings.ladder_base_rp,
        ladder_exponent: settings.ladder_exponent,
        ladder_divisions: settings.ladder_divisions,
        tier_roles_enabled: settings.tier_roles_enabled,
        tier_roles_exclusive: settings.tier_roles_exclusive,
        announce_channel_id: settings.announce_channel_id.clone(),
        announce_promotions: settings.announce_promotions,
        announce_demotions: settings.announce_demotions,
        announce_promotion_message: settings.announce_promotion_message.clone(),
        announce_demotion_message: settings.announce_demotion_message.clone(),
        global_leaderboard: settings.global_leaderboard,
        created_at: iso_date(&settings.created_at),
        updated_at: iso_date(&settings.updated_at),
    }
}
