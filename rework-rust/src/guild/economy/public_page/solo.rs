//! Who went the furthest alone, and the quests everyone runs for themselves: a
//! server without clans has a game too.
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    answers::ShownQuest,
    people::{PICTURE, unknown_adventurer},
};
use base_database::db::read_column;
use base_discord_people::present_members::{Known, known_members};
use entities_games::{
    rpg_profile as player,
    rpg_quest::{self as quest, RpgQuestScope},
    rpg_tower_config as tower, rpg_tower_profile as climber,
};

const MOST_RANKED: u64 = 20;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Solo {
    /// Left out when this part of the page couldn't be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    tower_enabled: Option<bool>,
    leaderboard: Vec<Ranked>,
    quests: Vec<ShownQuest>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ranked {
    user_id: String,
    rank: usize,
    display_name: String,
    avatar_url: Option<String>,
    level: i32,
    xp: i32,
    monsters_killed: i32,
    bosses_killed: i32,
    /// `None` when the Tower is off: the page says nothing of it.
    tower_floor: Option<i32>,
}

/// The rank of each player, best first; those equal share theirs.
fn ranks(players: &[player::Model]) -> Vec<usize> {
    let mut ranks: Vec<usize> = Vec::with_capacity(players.len());
    for (index, player) in players.iter().enumerate() {
        let before = index.checked_sub(1).map(|before| &players[before]);
        let is_equal = before.is_some_and(|one| (one.level, one.xp) == (player.level, player.xp));
        let rank = ranks.last().copied().filter(|_| is_equal);
        ranks.push(rank.unwrap_or(index + 1));
    }
    ranks
}

/// The best floor of each of `user_ids`; `None` when the Tower is off.
async fn floors(
    db: &ADb,
    data_id: &str,
    user_ids: &[&str],
) -> Result<Option<HashMap<String, i32>>, DbErr> {
    let owner = (tower::Column::GuildId, data_id);
    let is_on = read_column::<tower::Entity, bool>(db, tower::Column::Enabled, owner).await?;
    if is_on != Some(true) {
        return Ok(None);
    }
    let floors = search!(climber::Entity => GuildId eq data_id, UserId in (user_ids))
        .into_select()
        .select_only()
        .columns([climber::Column::UserId, climber::Column::BestFloorAllTime])
        .into_tuple::<(String, i32)>()
        .all(db)
        .await?;
    Ok(Some(floors.into_iter().collect()))
}

impl Solo {
    pub async fn read(db: &ADb, guild_id: &str, data_id: &str) -> Result<Self, DbErr> {
        let players = search!(player::Entity => GuildId eq data_id, desc Level, desc Xp)
            .limit(MOST_RANKED)
            .all(db);
        let quests = search!(quest::Entity =>
            GuildId eq data_id, Enabled eq true, Scope eq RpgQuestScope::Member, asc Name)
        .all(db);
        let (players, quests) = tokio::try_join!(players, quests)?;
        let user_ids: Vec<&str> = players
            .iter()
            .map(|player| player.user_id.as_str())
            .collect();
        let (known, floors) = tokio::try_join!(
            known_members(db, guild_id, &user_ids, PICTURE),
            floors(db, data_id, &user_ids),
        )?;

        let ranked = ranks(&players).into_iter().zip(&players);
        let leaderboard = ranked.map(|(rank, player)| {
            let user_id = &player.user_id;
            let who = known.get(user_id);
            let name = who.and_then(Known::shown_name).map(str::to_string);
            let picture = who.and_then(Known::picture);
            let floor = |floors: &HashMap<String, i32>| floors.get(user_id).copied().unwrap_or(0);
            Ranked {
                user_id: user_id.clone(),
                rank,
                display_name: name.unwrap_or_else(|| unknown_adventurer(user_id)),
                avatar_url: picture
                    .filter(|address| !address.is_empty())
                    .map(str::to_string),
                level: player.level,
                xp: player.xp,
                monsters_killed: player.total_monsters_killed,
                bosses_killed: player.total_bosses_killed,
                tower_floor: floors.as_ref().map(floor),
            }
        });
        let now = Utc::now();
        Ok(Self {
            tower_enabled: Some(floors.is_some()),
            leaderboard: leaderboard.collect(),
            quests: quests
                .iter()
                .map(|quest| ShownQuest::of(quest, now))
                .collect(),
        })
    }
}
