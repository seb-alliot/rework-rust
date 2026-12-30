//! What a condition counts of each member: messages, minutes in voice, guests, levels,
//! coins, reputation.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use sea_query::{Asterisk, Func};

use crate::entry_conditions::EntryCondition;
use base_database::{data_server::data_server_of, db::now};
use entities_community_life::giveaway::Model;
use entities_games::rpg_profile;
use entities_measures::{member_daily_stat as daily, member_invite as invite};
use entities_progression::{member_level, reputation_vote};

/// Each candidate with what the condition counts of them; one without a line is left out.
pub(super) async fn counted(
    db: &ADb,
    guild_id: &str,
    draw: &Model,
    condition: &EntryCondition<'_>,
    candidates: &[String],
) -> Result<Vec<(String, i64)>, DbErr> {
    let candidates = candidates.iter().map(String::as_str);
    match condition.kind {
        // Counted by server, even in a network.
        "messages" | "voice_minutes" => {
            let column = match condition.kind {
                "messages" => daily::Column::MessagesCount,
                _ => daily::Column::VoiceMinutes,
            };
            let mut days = daily::Entity::find()
                .select_only()
                .column(daily::Column::UserId)
                .column_as(column.sum(), "counted")
                .filter(daily::Column::GuildId.eq(guild_id))
                .filter(daily::Column::UserId.is_in(candidates));
            if let Some(from) = first_day(condition.period, draw.created_at) {
                days = days.filter(daily::Column::DateKey.gte(from));
            }
            let days = days.group_by(daily::Column::UserId);
            Ok(days.into_tuple().all(db).await?)
        }
        // The guests who left count no more. They are known by server, even in a network.
        "invites" => {
            let guests = invite::Entity::find()
                .select_only()
                .column(invite::Column::InviterId)
                .expr_as(Func::count(Expr::col(Asterisk)), "counted")
                .filter(invite::Column::GuildId.eq(guild_id))
                .filter(invite::Column::InviterId.is_in(candidates))
                .filter(invite::Column::LeftAt.is_null())
                .group_by(invite::Column::InviterId);
            Ok(guests.into_tuple().all(db).await?)
        }
        "level" | "xp" => {
            let column = match condition.kind {
                "level" => member_level::Column::Level,
                _ => member_level::Column::Xp,
            };
            let data_id = data_server_of(db, guild_id, member_level::Entity).await;
            let levels = member_level::Entity::find()
                .select_only()
                .columns([member_level::Column::UserId, column])
                .filter(member_level::Column::GuildId.eq(data_id))
                .filter(member_level::Column::UserId.is_in(candidates));
            Ok(widened(levels.into_tuple().all(db).await?))
        }
        "coins" => {
            let data_id = data_server_of(db, guild_id, rpg_profile::Entity).await;
            let owned = rpg_profile::Entity::find()
                .select_only()
                .columns([rpg_profile::Column::UserId, rpg_profile::Column::Balance])
                .filter(rpg_profile::Column::GuildId.eq(data_id))
                .filter(rpg_profile::Column::UserId.is_in(candidates));
            Ok(widened(owned.into_tuple().all(db).await?))
        }
        "reputation" => {
            let received = reputation_vote::Entity::find()
                .select_only()
                .column(reputation_vote::Column::ReceiverId)
                .column_as(reputation_vote::Column::Value.sum(), "counted")
                .filter(reputation_vote::Column::GuildId.eq(draw.guild_id.as_str()))
                .filter(reputation_vote::Column::ReceiverId.is_in(candidates))
                .group_by(reputation_vote::Column::ReceiverId);
            Ok(received.into_tuple().all(db).await?)
        }
        _ => Ok(Vec::new()),
    }
}

fn widened(rows: Vec<(String, i32)>) -> Vec<(String, i64)> {
    let rows = rows.into_iter();
    rows.map(|(user_id, count)| (user_id, i64::from(count)))
        .collect()
}

/// The day a period starts, in UTC; `None` for one without a start.
fn first_day(period: Option<&str>, started: NaiveDateTime) -> Option<String> {
    let from = match period? {
        "7d" => now() - TimeDelta::days(7),
        "30d" => now() - TimeDelta::days(30),
        "since_start" => started,
        _ => return None,
    };
    Some(from.format("%Y-%m-%d").to_string())
}
