//! `PATCH /ranked/config`: saves the settings of the ranking. A new ladder
//! spreads the members over its tiers at once, and the roles tied to a tier
//! that only changed its key follow it. The members' own roles follow at
//! their next points: moving thousands of them isn't what a slider is for.
use std::ops::RangeInclusive;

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
use crate::{
    bot::relay::forward_to_bot,
    cache::{self, shared_with_bot::forget_server_at_once},
    common::{
        db::{create_or_change, now},
        format::{iso_date, merged},
        response::Failure,
        sent_values::{cut, number},
    },
    entities::{
        ranked_config::{ActiveModel, Column, Model},
        ranked_member as ranked, ranked_tier_role as tier_role,
    },
    guild::{
        access::{InGuild, Own},
        network::data_server,
    },
};

/// The largest settings read: a ladder of a few dozen tiers.
const LARGEST_BODY: usize = 256 * 1024;
/// Discord refuses longer messages.
const LONGEST_MESSAGE: usize = 1800;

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
pub async fn apply(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<Value, Failure> {
    enter(&engine.db, member, Doing::Writing).await?;
    save(engine, member, sent).await
}

/// What is left out of `sent` stays as it was.
async fn save(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<Value, Failure> {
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
    let roles: Vec<Value> = tied_roles(db, guild_id)
        .await?
        .iter()
        .map(|(tier_key, role_id)| json!({ "tierKey": tier_key, "roleId": role_id }))
        .collect();
    Ok(json!({
        "config": shown(&saved),
        "ladder": shown_ladder(&after),
        "retiered": retiered,
        "tierRoles": roles,
    }))
}

/// The settings sent, each brought back within its bounds; what can't be read
/// is left as it was. The bounds matter: a share of points lost above 1 would
/// empty an account in a day.
fn changes_in(sent: &Value) -> ActiveModel {
    let share = |name: &str, bounds: RangeInclusive<f64>| {
        number(sent.get(name)).map_or(NotSet, |number| {
            Set(number.clamp(*bounds.start(), *bounds.end()))
        })
    };
    let whole = |name: &str, bounds: RangeInclusive<f64>| {
        number(sent.get(name)).map_or(NotSet, |number| {
            Set(number.clamp(*bounds.start(), *bounds.end()).round() as i32)
        })
    };
    let switch = |name: &str| {
        let on = sent.get(name).and_then(Value::as_bool);
        on.map_or(NotSet, Set)
    };
    // Emptied, it goes back to none, or to the usual text.
    let text = |name: &str, longest: usize| {
        sent.get(name).map_or(NotSet, |text| {
            let text = cut(text.as_str().unwrap_or_default().trim(), longest);
            Set((!text.is_empty()).then(|| text.to_string()))
        })
    };
    let ladder = sent.get("ladder").map_or(NotSet, |ladder| {
        Set((!ladder.is_null()).then(|| {
            let tiers = ladder::normalised(Some(ladder));
            tiers.iter().map(Tier::shown).collect()
        }))
    });

    ActiveModel {
        rp_per_xp: share("rpPerXp", 0.0..=10.0),
        reaction_rp: whole("reactionRp", 0.0..=100.0),
        reaction_daily_cap: whole("reactionDailyCap", 0.0..=500.0),
        daily_rp_cap: whole("dailyRpCap", 0.0..=1_000_000.0),
        streak_enabled: switch("streakEnabled"),
        streak_bonus_per_day: share("streakBonusPerDay", 0.0..=1.0),
        streak_max_bonus: share("streakMaxBonus", 0.0..=5.0),
        streak_grace_days: whole("streakGraceDays", 0.0..=7.0),
        streak_weekly_freezes: whole("streakWeeklyFreezes", 0.0..=7.0),
        streak_max_freezes: whole("streakMaxFreezes", 0.0..=14.0),
        decay_enabled: switch("decayEnabled"),
        decay_grace_days: whole("decayGraceDays", 0.0..=60.0),
        decay_rp_per_day: whole("decayRpPerDay", 0.0..=10_000.0),
        decay_percent_per_day: share("decayPercentPerDay", 0.0..=0.5),
        decay_floor_tier_key: text("decayFloorTierKey", usize::MAX),
        ladder,
        ladder_tier_count: whole("ladderTierCount", 2.0..=30.0),
        ladder_base_rp: whole("ladderBaseRp", 10.0..=5_000.0),
        ladder_exponent: share("ladderExponent", 1.0..=2.5),
        ladder_divisions: whole("ladderDivisions", 1.0..=5.0),
        tier_roles_enabled: switch("tierRolesEnabled"),
        tier_roles_exclusive: switch("tierRolesExclusive"),
        announce_channel_id: text("announceChannelId", usize::MAX),
        announce_promotions: switch("announcePromotions"),
        announce_demotions: switch("announceDemotions"),
        announce_promotion_message: text("announcePromotionMessage", LONGEST_MESSAGE),
        announce_demotion_message: text("announceDemotionMessage", LONGEST_MESSAGE),
        global_leaderboard: switch("globalLeaderboard"),
        ..Default::default()
    }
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

fn shown(settings: &Model) -> Value {
    merged([
        json!({
            "guildId": settings.guild_id,
            "enabled": settings.enabled,
            "rpPerXp": settings.rp_per_xp,
            "reactionRp": settings.reaction_rp,
            "reactionDailyCap": settings.reaction_daily_cap,
            "dailyRpCap": settings.daily_rp_cap,
            "streakEnabled": settings.streak_enabled,
            "streakBonusPerDay": settings.streak_bonus_per_day,
            "streakMaxBonus": settings.streak_max_bonus,
            "streakGraceDays": settings.streak_grace_days,
            "streakWeeklyFreezes": settings.streak_weekly_freezes,
            "streakMaxFreezes": settings.streak_max_freezes,
            "decayEnabled": settings.decay_enabled,
            "decayGraceDays": settings.decay_grace_days,
            "decayRpPerDay": settings.decay_rp_per_day,
            "decayPercentPerDay": settings.decay_percent_per_day,
            "decayFloorTierKey": settings.decay_floor_tier_key,
        }),
        json!({
            "ladder": settings.ladder,
            "ladderTierCount": settings.ladder_tier_count,
            "ladderBaseRp": settings.ladder_base_rp,
            "ladderExponent": settings.ladder_exponent,
            "ladderDivisions": settings.ladder_divisions,
            "tierRolesEnabled": settings.tier_roles_enabled,
            "tierRolesExclusive": settings.tier_roles_exclusive,
            "announceChannelId": settings.announce_channel_id,
            "announcePromotions": settings.announce_promotions,
            "announceDemotions": settings.announce_demotions,
            "announcePromotionMessage": settings.announce_promotion_message,
            "announceDemotionMessage": settings.announce_demotion_message,
            "globalLeaderboard": settings.global_leaderboard,
            "createdAt": iso_date(&settings.created_at),
            "updatedAt": iso_date(&settings.updated_at),
        }),
    ])
}
