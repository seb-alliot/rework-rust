//! The Wrapped, the recap of a year.

// `model!` looks for the tables it refers to beside its own.
use entities_servers::guild;

#[path = "wrapped/member_gain_daily_stat.rs"]
pub mod member_gain_daily_stat;
#[path = "wrapped/member_hourly_stat.rs"]
pub mod member_hourly_stat;
#[path = "wrapped/member_role_gain.rs"]
pub mod member_role_gain;
#[path = "wrapped/message_reaction_daily_stat.rs"]
pub mod message_reaction_daily_stat;
#[path = "wrapped/shield_raid_log.rs"]
pub mod shield_raid_log;
#[path = "wrapped/staff_grade_change.rs"]
pub mod staff_grade_change;
#[path = "wrapped/voice_co_presence_daily_stat.rs"]
pub mod voice_co_presence_daily_stat;
#[path = "wrapped_reactions/wrapped_announcement.rs"]
pub mod wrapped_announcement;
#[path = "wrapped/wrapped_baseline.rs"]
pub mod wrapped_baseline;
#[path = "wrapped_snapshots/wrapped_guild_setting.rs"]
pub mod wrapped_guild_setting;
#[path = "wrapped_reactions/wrapped_slide_reaction.rs"]
pub mod wrapped_slide_reaction;
#[path = "wrapped_snapshots/wrapped_snapshot.rs"]
pub mod wrapped_snapshot;
