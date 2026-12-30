//! `POST /ranked/members/{user_id}/adjust`: gives points to a member, or takes some.
//! The tier, its role and the announcement follow, as when they are earned.
use runique::prelude::serde_json::Value;
use runique::sea_orm::{ActiveValue::Unchanged, TransactionTrait};
use runique::{prelude::*, translation::t};

use super::{
    Doing, enter,
    ladder::{self, Tier},
    tier_announcement,
    tier_roles::on_member::TierRoles,
};
use base_database::db::now;
use base_database::ranked_settings;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::is_discord_id, sent_values::number};
use entities_progression::{
    ranked_config,
    ranked_member::{ActiveModel, Column, Entity},
    ranked_rp_log as movement,
};
use guild_core::{access::Own, network::data_server_of};

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// What a movement of points did.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moved {
    pub rp_before: i32,
    pub rp_after: i32,
    pub granted: i32,
    pub tier_before: Tier,
    pub tier_after: Tier,
    /// How many tiers up; under 0, down.
    pub tier_shift: i64,
    pub streak_days: i32,
}

#[derive(Serialize)]
pub struct AdjustAnswer {
    /// `null` when nothing moved: nobody goes under 0.
    pub result: Option<Moved>,
}

pub async fn adjust(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    if !is_discord_id(&user_id) {
        return Err(refused("api.member_id_invalid"));
    }
    let delta = number(sent.get("delta")).map_or(0.0, f64::trunc) as i64;
    if delta == 0 {
        return Err(refused("api.ranked_points_invalid"));
    }
    let detail = sent.get("reason").and_then(Value::as_str);

    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let settings = ranked_settings::settings(db, &data_id).await?;
    let tiers = ladder::in_force(settings.as_ref());
    let result = move_points(db, &data_id, &user_id, delta, detail, &tiers).await?;
    if let (Some(moved), Some(settings)) = (result.clone(), settings) {
        let (engine, guild_id) = (engine.clone(), member.guild_id.clone());
        tokio::spawn(async move {
            follow(&engine.db, &guild_id, &user_id, &moved, &settings).await;
        });
    }
    Ok(Json(AdjustAnswer { result }).into_response())
}

/// Adds `delta` to the points of a member, never under 0; `None` when that changes
/// nothing.
async fn move_points(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    delta: i64,
    detail: Option<&str>,
    tiers: &[Tier],
) -> Result<Option<Moved>, DbErr> {
    let transaction = db.begin().await?;
    let line = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::insert(line)
        .on_conflict_do_nothing_on([Column::GuildId, Column::UserId])
        .exec_without_returning(&transaction)
        .await?;
    // Held: two movements at once follow each other.
    let before = search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(before) = before else {
        return Ok(None);
    };
    let rp_before = Ord::max(0, before.rp);
    let rp_after = i64::from(rp_before)
        .saturating_add(delta)
        .clamp(0, i64::from(i32::MAX)) as i32;
    let granted = rp_after - rp_before;
    if granted == 0 {
        return Ok(None);
    }

    let reached = |points: i32| ladder::place_on_ladder(i64::from(points), tiers).tier;
    let (tier_before, tier_after) = (reached(rp_before), reached(rp_after));
    let index_of = |tier: &Tier| tiers.iter().position(|each| each.key == tier.key);
    let index_of = |tier: &Tier| index_of(tier).unwrap_or(0) as i64;
    let tier_shift = index_of(tier_after) - index_of(tier_before);
    let is_new_peak = rp_after >= before.peak_rp && tier_shift > 0;
    let peak_tier_key = match before.peak_tier_key {
        _ if is_new_peak => tier_after.key.clone(),
        Some(peak) => peak,
        None => tier_before.key.clone(),
    };
    let changes = ActiveModel {
        id: Unchanged(before.id),
        rp: Set(rp_after),
        peak_rp: Set(Ord::max(before.peak_rp, rp_after)),
        peak_tier_key: Set(Some(peak_tier_key)),
        tier_key: Set(tier_after.key.clone()),
        // Only at a change of tier: it would else show the present one.
        previous_tier_key: if tier_shift == 0 {
            NotSet
        } else {
            Set(Some(tier_before.key.clone()))
        },
        // What is taken back was still earned.
        total_rp_earned: Set(before.total_rp_earned.saturating_add(Ord::max(0, granted))),
        ..Default::default()
    };
    changes.update(&transaction).await?;
    let written = movement::ActiveModel {
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        delta: Set(granted),
        rp_after: Set(rp_after),
        source: Set("manual".to_string()),
        detail: Set(detail.map(str::to_string)),
        ..Default::default()
    };
    written.insert(&transaction).await?;
    transaction.commit().await?;
    Ok(Some(Moved {
        rp_before,
        rp_after,
        granted,
        tier_before: tier_before.clone(),
        tier_after: tier_after.clone(),
        tier_shift,
        streak_days: before.streak_days,
    }))
}

/// Gives the role of the tier and tells of it. At each movement, not only when the tier
/// changes: nobody ever climbs to the first one, nor gets a role made after they climbed.
async fn follow(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    moved: &Moved,
    settings: &ranked_config::Model,
) {
    match TierRoles::given(db, guild_id, Some(settings)).await {
        Ok(Some(roles)) => {
            let tier = &moved.tier_after.key;
            roles.give_or_log(guild_id, user_id, tier).await;
        }
        Ok(None) => {}
        Err(error) => tracing::error!(%error, guild_id, "rôles de palier illisibles"),
    }
    if moved.tier_shift != 0 {
        tier_announcement::send(db, guild_id, user_id, moved, settings).await;
    }
}
