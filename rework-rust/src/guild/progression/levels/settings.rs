//! The settings of the levels a gain needs.
use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use super::Curve;
use entities_progression::level_config;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "level_config::Entity")]
struct Saved {
    level_up_channel_id: Option<String>,
    level_up_message: String,
    stack_rewards: bool,
    curve_base_xp: i32,
    curve_linear_xp: i32,
    curve_exponent: f64,
    max_level: i32,
    daily_xp_cap: i32,
}

/// Those of a server that never opened its levels are the usual ones.
#[derive(Default)]
pub struct LevelSettings {
    pub curve: Curve,
    /// A channel, `DM`, or the channel the member gained their XP in.
    pub channel_id: Option<String>,
    /// Empty for the usual one.
    pub message: String,
    /// Whether the roles of the levels below are kept.
    pub stacks_roles: bool,
    /// The most XP being active gives a member in a day; 0 for no limit.
    pub daily_cap: i64,
}

impl LevelSettings {
    pub async fn read(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let saved: Option<Saved> = level_config::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await?;
        Ok(saved.map_or_else(Self::default, |saved| Self {
            curve: Curve::normalised(
                Some(f64::from(saved.curve_base_xp)),
                Some(f64::from(saved.curve_linear_xp)),
                Some(saved.curve_exponent),
                Some(f64::from(saved.max_level)),
            ),
            channel_id: saved
                .level_up_channel_id
                .filter(|channel_id| !channel_id.is_empty()),
            message: saved.level_up_message,
            stacks_roles: saved.stack_rewards,
            daily_cap: i64::from(saved.daily_xp_cap),
        }))
    }
}
