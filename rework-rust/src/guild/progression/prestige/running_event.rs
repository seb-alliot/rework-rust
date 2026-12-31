//! The event that multiplies the points earned right now, and what it gave.
use runique::prelude::*;
use sea_query::ExprTrait;

use super::earned_points::{Activity, Source};
use base_database::db::now;
use base_redis::shared_with_bot::{keep, kept, kept_as};
use entities_progression::ranked_event::{Column, Entity, RankedEventStatus};

const KEPT_SECONDS: u64 = 20;
const SEEN_SECONDS: u64 = 6 * 3600;
/// What is kept for a server without an event: most of them, at every message.
const NONE: &str = "none";

/// As the TypeScript bot keeps it (`rankedEventService.ts`), apart from what neither of the
/// two reads there.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Running {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    multiplier: f64,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
}

/// An event that multiplies the points of an activity.
pub(super) struct Bonus {
    pub event_id: String,
    pub multiplier: f64,
}

/// The one in force for `source`. An event that can't be read is one that isn't there.
pub(super) async fn bonus(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
    source: Source,
) -> Option<Bonus> {
    let running = running(engine, guild_id, data_id)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id, "événement de prestige illisible");
            None
        })?;
    let is_about = match running.kind.as_str() {
        "MESSAGE_RUSH" => source == Source::Activity(Activity::Written),
        "REACTION_STORM" => source == Source::Reaction,
        "VOCAL_TIME" => source == Source::Activity(Activity::Voice),
        "CUSTOM" => true,
        _ => false,
    };
    is_about.then(|| Bonus {
        multiplier: f64::max(1.0, running.multiplier),
        event_id: running.id,
    })
}

/// Where the one in force is kept.
pub(super) fn key(guild_id: &str) -> String {
    format!("guild:{guild_id}:ranked_active_event")
}

async fn running(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
) -> Result<Option<Running>, DbErr> {
    let key = key(guild_id);
    if let Some(found) = kept(engine, &key).await {
        if found.as_str() == Some(NONE) {
            return Ok(None);
        }
        // It may have been kept past its end.
        let now = Utc::now();
        if let Ok(event) = serde_json::from_value::<Running>(found)
            && event.starts_at <= now
            && now < event.ends_at
        {
            return Ok(Some(event));
        }
    }
    let event = search!(Entity =>
        GuildId eq data_id,
        Status in ([RankedEventStatus::Scheduled, RankedEventStatus::Running]),
        StartsAt lte now(),
        EndsAt gt now(),
        desc Multiplier)
    .first(&engine.db)
    .await?;
    let running = event.map(|event| Running {
        id: event.id,
        kind: event.kind,
        multiplier: event.multiplier,
        starts_at: event.starts_at.and_utc(),
        ends_at: event.ends_at.and_utc(),
    });
    match &running {
        Some(running) => keep(engine, &key, running, KEPT_SECONDS).await,
        None => keep(engine, &key, NONE, KEPT_SECONDS).await,
    }
    Ok(running)
}

/// Adds to what the event gave the share of `points` that is due to it, for the staff to
/// tell whether it worked. A member counts once among those who took part.
pub(super) async fn count_bonus(
    engine: &AEngine,
    bonus: &Bonus,
    user_id: &str,
    points: i64,
) -> Result<(), DbErr> {
    let share = (points as f64 * (1.0 - 1.0 / bonus.multiplier)).round() as i32;
    if share <= 0 {
        return Ok(());
    }
    let key = format!("ranked_event:{}:participant:{user_id}", bonus.event_id);
    let is_new = kept_as::<bool>(engine, &key).await != Some(true);
    if is_new {
        keep(engine, &key, &true, SEEN_SECONDS).await;
    }
    let given = Expr::col(Column::BonusRpGranted).add(share);
    let mut change = Entity::update_many()
        .col_expr(Column::BonusRpGranted, given)
        .col_expr(Column::UpdatedAt, Expr::value(now()));
    if is_new {
        let more = Expr::col(Column::Participants).add(1);
        change = change.col_expr(Column::Participants, more);
    }
    change
        .filter(Column::Id.eq(bonus.event_id.as_str()))
        .exec(&engine.db)
        .await?;
    Ok(())
}
