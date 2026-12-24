//! How hard the tower gets, and the shards it gives.
use runique::prelude::*;

use crate::{figures::Figure, tower::settings::Settings};
use pages_core::dashboard::shared::writing::translated_texts::text_with;

/// The bot's own limits (`rpgTowerPolicy.ts`).
pub(super) const INHERITED: (i64, i64) = (0, 300);

pub(super) const OF_TITLES: (i64, i64) = (0, 200);

const GROWTH: (i64, i64) = (1, 30);

const BLESSING_EVERY: (i64, i64) = (0, 20);

const MOST_BLESSINGS: (i64, i64) = (1, 12);

const IDLE: (i64, i64) = (5, 1440);

const SHARDS: (i64, i64) = (0, 1000);

const SHARD_CAP: (i64, i64) = (0, 1_000_000);

const PERCENT: (i64, i64) = (0, 100);

/// Settings shown on demand.
#[derive(Serialize)]
pub(super) struct More {
    label: String,
    figures: Vec<Figure>,
}

impl More {
    pub(super) fn of(figures: Vec<Figure>) -> Self {
        Self {
            label: text_with(
                "eco_tower_advanced_show",
                &[("count", &figures.len().to_string())],
            ),
            figures,
        }
    }
}

impl Settings {
    pub(super) fn difficulty(&self) -> [Figure; 2] {
        [
            Figure::of(
                "floorGrowthPercent",
                "eco_tower_field_growth",
                self.floor_growth_percent,
                GROWTH,
            )
            .hinted("eco_tower_field_growth_hint"),
            Figure::of(
                "blessingEvery",
                "eco_tower_field_blessing",
                self.blessing_every,
                BLESSING_EVERY,
            )
            .hinted("eco_tower_field_blessing_map_hint"),
        ]
    }

    pub(super) fn more_difficulty(&self) -> Vec<Figure> {
        vec![
            Figure::of(
                "maxBlessings",
                "eco_tower_field_max_blessings",
                self.max_blessings,
                MOST_BLESSINGS,
            )
            .hinted("eco_tower_field_max_blessings_hint"),
            Figure::of(
                "idleTimeoutMinutes",
                "eco_tower_field_idle",
                self.idle_timeout_minutes,
                IDLE,
            )
            .hinted("eco_tower_field_idle_hint"),
        ]
    }

    pub(super) fn shards(&self) -> [Figure; 2] {
        [
            Figure::of(
                "shardsPerFloor",
                "eco_tower_field_shards",
                self.shards_per_floor,
                SHARDS,
            )
            .hinted("eco_tower_field_shards_hint"),
            Figure::of(
                "deathShardPercent",
                "eco_tower_field_death",
                self.death_shard_percent,
                PERCENT,
            )
            .hinted("eco_tower_field_death_hint"),
        ]
    }

    pub(super) fn more_shards(&self) -> Vec<Figure> {
        vec![
            Figure::of(
                "shardsPerRoom",
                "eco_tower_field_shards_room",
                self.shards_per_room,
                SHARDS,
            )
            .hinted("eco_tower_field_shards_room_hint"),
            Figure::of(
                "leaveShardPercent",
                "eco_tower_field_leave",
                self.leave_shard_percent,
                PERCENT,
            )
            .hinted("eco_tower_field_leave_hint"),
            Figure::of(
                "weeklyShardCap",
                "eco_tower_field_cap",
                self.weekly_shard_cap,
                SHARD_CAP,
            )
            .hinted("eco_tower_field_cap_hint"),
            Figure::of(
                "skillPrice",
                "eco_tower_field_skill_price",
                self.skill_price,
                SHARDS,
            )
            .hinted("eco_tower_field_skill_price_hint"),
        ]
    }
}
