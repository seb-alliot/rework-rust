//! The place of a link among those of the server, by whom they brought.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use super::percent;
use entities_measures::member_invite::{Column, Entity};

const MOST_SHOWN: usize = 5;

pub(super) async fn of(db: &ADb, guild_id: &str, code: &str) -> Result<Value, DbErr> {
    let mut ranked: Vec<(String, i64)> = Entity::find()
        .select_only()
        .column(Column::InviteCode)
        .column_as(Column::Id.count(), "joins")
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::InviteCode.is_not_null())
        .group_by(Column::InviteCode)
        .into_tuple()
        .all(db)
        .await?;
    ranked.sort_by_key(|(_, joins)| std::cmp::Reverse(*joins));
    let count = |joins: i64| usize::try_from(joins).unwrap_or_default();
    let total: usize = ranked.iter().map(|(_, joins)| count(*joins)).sum();
    let place = ranked.iter().position(|(known, _)| known == code);
    let top: Vec<Value> = ranked
        .iter()
        .take(MOST_SHOWN)
        .map(|(code, joins)| json!({ "code": code, "joins": joins }))
        .collect();
    Ok(json!({
        "rank": place.map(|place| place + 1),
        "totalCodes": ranked.len(),
        "sharePct": place.and_then(|place| percent(count(ranked[place].1), total)),
        "topCodes": top,
    }))
}
