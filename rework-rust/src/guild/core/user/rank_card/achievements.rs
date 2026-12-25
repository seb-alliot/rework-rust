//! What a member earned, as the dashboard reads it. Reading it writes down
//! the achievements just reached: those are kept for good, apart from the
//! ones the catalogue says can be lost.
use runique::prelude::serde_json::{Map, Value, json};
use runique::prelude::*;

use super::{
    catalogue::{ACHIEVEMENTS, Achievement, MANUAL},
    measures::{self, MEASURES},
};
use base_cache::rank_cards;
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_progression::user_achievement::{ActiveModel, Column, Entity};

/// Opens the whole catalogue to the Kotbo team, without being written down:
/// someone who leaves the team keeps only what they reached.
const KOTBO_STAFF: &str = "kotbo_staff";

pub fn state_key(user_id: &str) -> String {
    format!("user:{user_id}:achievements")
}

/// Where the bot keeps what it may draw on the member's card.
pub fn drawable_key(user_id: &str) -> String {
    format!("user:{user_id}:achievements_render")
}

fn is_manual(achievement: &Achievement) -> bool {
    achievement.metric == MANUAL
}

/// The identifiers of what `state` says the member holds.
pub fn earned_in(state: &Value) -> HashSet<String> {
    let unlocked = state["unlocked"].as_array();
    let ids = unlocked
        .into_iter()
        .flatten()
        .filter_map(|one| one["id"].as_str());
    ids.map(String::from).collect()
}

/// `{ unlocked, metrics }`: the achievements held, and how far the member is
/// on each measure.
pub async fn achievements_of_member(engine: &AEngine, user_id: &str) -> Result<Value, Failure> {
    let key = state_key(user_id);
    if let Some(kept) = rank_cards::read(engine, &key).await {
        return Ok(kept);
    }
    let db = &engine.db;
    let written: Vec<(String, NaiveDateTime)> = Entity::find()
        .select_only()
        .columns([Column::AchievementId, Column::UnlockedAt])
        .filter(Column::UserId.eq(user_id))
        .into_tuple()
        .all(db)
        .await?;
    let mut written_at: HashMap<String, NaiveDateTime> = written.into_iter().collect();

    let mut measured: HashMap<&str, f64> = HashMap::from([(MANUAL, 0.0)]);
    for measure in MEASURES {
        let tiers = || ACHIEVEMENTS.iter().filter(|one| one.metric == measure);
        // Every tier is held for good: reading the measure would change nothing.
        if tiers().all(|one| !one.revocable && written_at.contains_key(one.id)) {
            let highest = tiers().map(|one| one.threshold).fold(0.0, f64::max);
            measured.insert(measure, highest);
            continue;
        }
        let reached = match measures::read(db, measure, user_id).await {
            Ok(reached) => reached,
            // A measure that can be lost read as 0 would take away what the
            // member picked, and the next save would erase it: better to fail.
            Err(error) if tiers().any(|one| one.revocable) => return Err(error.into()),
            Err(error) => {
                tracing::warn!(%error, measure, user_id, "mesure de succès illisible");
                0.0
            }
        };
        measured.insert(measure, reached);
    }

    let is_reached = |one: &Achievement| {
        !is_manual(one) && measured.get(one.metric).copied().unwrap_or(0.0) >= one.threshold
    };
    let new: Vec<&Achievement> = ACHIEVEMENTS
        .iter()
        .filter(|one| is_reached(one) && !one.revocable && !written_at.contains_key(one.id))
        .collect();
    if !new.is_empty() {
        let unlocked_at = now();
        let lines = new.iter().map(|one| ActiveModel {
            user_id: Set(user_id.to_string()),
            achievement_id: Set(one.id.to_string()),
            unlocked_at: Set(unlocked_at),
            ..Default::default()
        });
        Entity::insert_many(lines)
            .on_conflict_do_nothing()
            .exec_without_returning(db)
            .await?;
        for one in new {
            written_at.insert(one.id.to_string(), unlocked_at);
        }
        rank_cards::forget(engine, &drawable_key(user_id)).await;
    }

    let is_staff = ACHIEVEMENTS
        .iter()
        .any(|one| one.id == KOTBO_STAFF && is_reached(one));
    let unlocked: Vec<Value> = ACHIEVEMENTS
        .iter()
        .filter_map(|one| {
            let is_earned = if one.revocable {
                is_reached(one)
            } else {
                written_at.contains_key(one.id)
            };
            (is_earned || (is_staff && !is_manual(one))).then(|| {
                json!({
                    "id": one.id,
                    "unlockedAt": written_at.get(one.id).map(iso_date),
                    "grantedByStaff": !is_earned,
                })
            })
        })
        .collect();
    let metrics: Map<String, Value> = measured
        .into_iter()
        .map(|(measure, reached)| (measure.to_string(), json!(reached)))
        .collect();
    let state = json!({ "unlocked": unlocked, "metrics": metrics });
    rank_cards::keep(engine, &key, &state).await;
    Ok(state)
}
