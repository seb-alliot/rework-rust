//! The dungeons a server opened, as one player stands before each.
use runique::prelude::*;

use super::{
    entrance::Reopens,
    floors::{Bosses, Floor, Playable},
    settlement::Outcome,
};
use entities_games::{
    rpg_dungeon::{Entity as Dungeons, Model as Dungeon},
    rpg_dungeon_run::{Column, Entity},
    rpg_title::{Column as Title, Entity as Titles},
};
use guild_progression::players::Playing;

pub struct Listed {
    pub dungeon: Dungeon,
    /// When this player may come back.
    pub opens_at: Option<NaiveDateTime>,
    /// How often they finished it.
    pub clears: i64,
    /// The titles of the chest and of the prize.
    pub chest_title: Option<String>,
    pub first_title: Option<String>,
}

pub struct Hall {
    /// By the level they ask for, then by name.
    pub dungeons: Vec<Listed>,
    bosses: Bosses,
}

impl Hall {
    pub async fn of(player: &impl Playing) -> Result<Self, DbErr> {
        let (db, data_id) = (player.db(), player.data_id());
        let dungeons = search!(Dungeons =>
            GuildId eq data_id, Enabled eq true, asc LevelRequired, asc Name)
        .all(db)
        .await?;
        let title_ids: Vec<&str> = dungeons
            .iter()
            .flat_map(|one| [&one.completion_title_id, &one.first_clear_title_id])
            .filter_map(|id| id.as_deref())
            .collect();
        let (bosses, titles, played) = tokio::try_join!(
            Bosses::of(player),
            names_of(db, title_ids),
            played_by(player)
        )?;
        let titled = |id: Option<&String>| titles.get(id?).cloned();
        let dungeons = dungeons.into_iter().map(|dungeon| {
            let played = played.get(&dungeon.id).copied().unwrap_or_default();
            Listed {
                opens_at: dungeon.opens_again_at(played.last),
                clears: played.clears,
                chest_title: titled(dungeon.completion_title_id.as_ref()),
                first_title: titled(dungeon.first_clear_title_id.as_ref()),
                dungeon,
            }
        });
        Ok(Self {
            dungeons: dungeons.collect(),
            bosses,
        })
    }

    pub fn floors_of<'a>(&'a self, listed: &'a Listed) -> Vec<Floor<'a>> {
        let names = listed.dungeon.boss_names.as_deref();
        self.bosses.floors(names.unwrap_or_default())
    }

    /// Whether a player of `level` may come in. Want of energy or health closes nothing.
    pub fn is_open(&self, listed: &Listed, level: i32) -> bool {
        listed.opens_at.is_none()
            && level >= listed.dungeon.level_required
            && self.floors_of(listed).are_playable()
    }
}

async fn names_of(db: &ADb, title_ids: Vec<&str>) -> Result<HashMap<String, String>, DbErr> {
    if title_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let titles: Vec<(String, String)> = search!(Titles => Id in (title_ids))
        .into_select()
        .select_only()
        .columns([Title::Id, Title::Name])
        .into_tuple()
        .all(db)
        .await?;
    Ok(titles.into_iter().collect())
}

/// What a player did in a dungeon.
#[derive(Clone, Copy, Default)]
struct Played {
    last: Option<NaiveDateTime>,
    clears: i64,
}

async fn played_by(player: &impl Playing) -> Result<HashMap<String, Played>, DbErr> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    let runs: Vec<(String, String, i64, NaiveDateTime)> =
        search!(Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
            .columns([Column::DungeonId, Column::Status])
            .column_as(Column::Id.count(), "runs")
            .column_as(Column::StartedAt.max(), "last")
            .group_by(Column::DungeonId)
            .group_by(Column::Status)
            .into_tuple()
            .all(player.db())
            .await?;
    let mut played: HashMap<String, Played> = HashMap::new();
    for (dungeon_id, status, count, last) in runs {
        let known = played.entry(dungeon_id).or_default();
        known.last = Ord::max(known.last, Some(last));
        if status == Outcome::Completed.written() {
            known.clears = count;
        }
    }
    Ok(played)
}
