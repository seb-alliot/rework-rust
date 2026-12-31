//! The best of all the raids of a server (`getRaidLeaderboard`).
use runique::prelude::*;

use crate::raids::raid::{MOST_STRIKERS, Striker, hardest_strikers};
use base_writing::format::name_sort_key;
use entities_games::{rpg_raid as raid, rpg_raid_assault as assault, rpg_raid_team as team};

pub struct StrikerLine {
    pub user_id: String,
    pub damage: i64,
    pub assaults: i64,
    pub killing_blows: i64,
}

/// A team, and how many bosses it brought down.
pub struct Slayers {
    pub name: String,
    pub kills: usize,
}

pub struct Standings {
    pub strikers: Vec<StrikerLine>,
    pub teams: Vec<Slayers>,
}

pub async fn standings(db: &ADb, data_id: &str) -> Result<Standings, DbErr> {
    let strikers = hardest_strikers(db, assault::Column::GuildId.eq(data_id));
    let (strikers, teams) = tokio::try_join!(strikers, slayers(db, data_id))?;
    let blows = killing_blows(db, data_id, &strikers).await?;
    let strikers = strikers
        .into_iter()
        .map(|(user_id, damage, assaults)| StrikerLine {
            damage: damage.unwrap_or(0),
            assaults,
            killing_blows: blows.get(&user_id).copied().unwrap_or(0),
            user_id,
        });
    Ok(Standings {
        strikers: strikers.collect(),
        teams,
    })
}

async fn killing_blows(
    db: &ADb,
    data_id: &str,
    strikers: &[Striker],
) -> Result<HashMap<String, i64>, DbErr> {
    let user_ids = strikers.iter().map(|(user_id, ..)| user_id.as_str());
    let blows: Vec<(String, i64)> = assault::Entity::find()
        .select_only()
        .column(assault::Column::UserId)
        .column_as(assault::Column::Id.count(), "blows")
        .filter(assault::Column::GuildId.eq(data_id))
        .filter(assault::Column::KillingBlow.eq(true))
        .filter(assault::Column::UserId.is_in(user_ids))
        .group_by(assault::Column::UserId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(blows.into_iter().collect())
}

/// Counted in bosses and not in damage: a crowd always deals more. A team goes by the name
/// it had in its last raid.
async fn slayers(db: &ADb, data_id: &str) -> Result<Vec<Slayers>, DbErr> {
    let downed: Vec<(String, String)> = team::Entity::find()
        .select_only()
        .columns([team::Column::TeamKey, team::Column::TeamName])
        .inner_join(raid::Entity)
        .filter(raid::Column::GuildId.eq(data_id))
        .filter(team::Column::DefeatedAt.is_not_null())
        .order_by_desc(raid::Column::OpensAt)
        .into_tuple()
        .all(db)
        .await?;
    let mut by_team: HashMap<String, Slayers> = HashMap::new();
    for (key, name) in downed {
        let team = by_team.entry(key).or_insert(Slayers { name, kills: 0 });
        team.kills += 1;
    }
    let mut teams: Vec<Slayers> = by_team.into_values().collect();
    teams.sort_by_cached_key(|team| (std::cmp::Reverse(team.kills), name_sort_key(&team.name)));
    teams.truncate(MOST_STRIKERS as usize);
    Ok(teams)
}
