//! The levels, the seasons, the reputation and the boosts.

// `model!` looks for the tables it refers to beside its own.
use entities_servers::guild;

#[path = "levels/activity_role.rs"]
pub mod activity_role;
#[path = "levels/auto_leaderboard.rs"]
pub mod auto_leaderboard;
#[path = "boosts/boost_event.rs"]
pub mod boost_event;
#[path = "bump/bump_state.rs"]
pub mod bump_state;
#[path = "boosts/guild_boost_snapshot.rs"]
pub mod guild_boost_snapshot;
#[path = "levels/level_config.rs"]
pub mod level_config;
#[path = "levels/level_role_reward.rs"]
pub mod level_role_reward;
#[path = "leveling_seasons/leveling_season.rs"]
pub mod leveling_season;
#[path = "levels/member_level.rs"]
pub mod member_level;
#[path = "rank_card/rank_card_preference.rs"]
pub mod rank_card_preference;
#[path = "rank_card/rank_card_supporter.rs"]
pub mod rank_card_supporter;
#[path = "ranked/ranked_config.rs"]
pub mod ranked_config;
#[path = "ranked/ranked_event.rs"]
pub mod ranked_event;
#[path = "ranked/ranked_member.rs"]
pub mod ranked_member;
#[path = "ranked/ranked_rp_log.rs"]
pub mod ranked_rp_log;
#[path = "ranked/ranked_season_entry.rs"]
pub mod ranked_season_entry;
#[path = "ranked/ranked_tier_role.rs"]
pub mod ranked_tier_role;
#[path = "reputation/reputation_config.rs"]
pub mod reputation_config;
#[path = "reputation/reputation_tier.rs"]
pub mod reputation_tier;
#[path = "reputation/reputation_vote.rs"]
pub mod reputation_vote;
#[path = "leveling_seasons/season_baseline.rs"]
pub mod season_baseline;
#[path = "leveling_seasons/season_snapshot.rs"]
pub mod season_snapshot;
#[path = "starboard/starboard_config.rs"]
pub mod starboard_config;
#[path = "starboard/starboard_entry.rs"]
pub mod starboard_entry;
#[path = "rank_card/user_achievement.rs"]
pub mod user_achievement;
#[path = "levels/xp_boost.rs"]
pub mod xp_boost;
