//! The monsters of a server, and how a player fared against each (`rpgBestiaryStatsService.ts`).
//! All of it comes from the journal of the fights.
use runique::prelude::*;
use runique::sea_orm::FromQueryResult;

use crate::fights::creatures::{Prey, Wilds};
use base_writing::format::name_sort_key;
use entities_games::{
    rpg_battle::{Column as Battle, Entity as Battles},
    rpg_monster::Model as Monster,
    rpg_monster_first_kill::{Entity as FirstKills, Model as FirstKill},
    rpg_profile::Model as Player,
    rpg_title as title,
};
use guild_economy::creatures::known_monsters::Bestiary;
use guild_progression::players::Playing;

/// How a player fared against a creature.
#[derive(Clone, Copy, Debug, Default)]
pub struct Record {
    pub kills: i64,
    pub defeats: i64,
    /// The most damage dealt in a single fight.
    pub best: i32,
    pub dealt: i64,
    pub taken: i64,
    pub coins: i64,
    pub xp: i64,
    pub last_fought_at: Option<NaiveDateTime>,
}

impl Record {
    /// A creature never fought only tells its level.
    pub const fn is_discovered(&self) -> bool {
        self.kills + self.defeats > 0
    }

    fn add(&mut self, fights: &Fights) {
        if fights.won {
            self.kills += fights.count;
        } else {
            self.defeats += fights.count;
        }
        self.best = Ord::max(self.best, fights.best);
        self.dealt += fights.dealt;
        self.taken += fights.taken;
        self.coins += fights.coins;
        self.xp += fights.xp;
        self.last_fought_at = Ord::max(self.last_fought_at, Some(fights.last));
    }
}

/// The fights of the same end against the same creature.
#[derive(FromQueryResult)]
struct Fights {
    monster_id: String,
    monster_name: String,
    won: bool,
    count: i64,
    best: i32,
    dealt: i64,
    taken: i64,
    coins: i64,
    xp: i64,
    last: NaiveDateTime,
}

/// A creature, and what the player knows of it.
#[derive(Clone)]
pub struct Entry {
    pub creature: Monster,
    pub record: Record,
}

/// Every creature the server plays with, the weakest first.
pub struct HuntBook {
    pub entries: Vec<Entry>,
}

/// All the fights of a player together.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tally {
    pub discovered: usize,
    pub kills: i64,
    pub defeats: i64,
    pub bosses: i64,
}

impl Tally {
    /// The share of victories, in percent; 0 without any fight.
    pub fn win_percent(&self) -> i64 {
        let fought = self.kills + self.defeats;
        if fought == 0 {
            return 0;
        }
        (self.kills as f64 / fought as f64 * 100.0).round() as i64
    }
}

impl HuntBook {
    pub async fn read(player: &impl Playing) -> Result<Self, DbErr> {
        let (db, data_id) = (player.db(), player.data_id());
        let known = Bestiary::<Monster>::complete(db, data_id);
        let (known, fights) = tokio::try_join!(known, fights_of(player))?;
        let mut entries: Vec<Entry> = known
            .shown()
            .filter(|creature| creature.enabled)
            .map(|creature| Entry {
                creature: creature.clone(),
                record: Record::default(),
            })
            .collect();
        entries.sort_by_cached_key(|entry| {
            (entry.creature.level, name_sort_key(&entry.creature.name))
        });

        // Bot: the fights were looked for by the identifier of the creature alone. A shipped
        // one the server changes gets another: it was unknown again, its record at zero.
        let places = |key: fn(&Monster) -> &str| -> HashMap<String, usize> {
            let creatures = entries.iter().enumerate();
            creatures
                .map(|(at, entry)| (key(&entry.creature).to_string(), at))
                .collect()
        };
        let (by_id, by_name) = (
            places(|one| one.id.as_str()),
            places(|one| one.name.as_str()),
        );
        for fights in &fights {
            let at = by_id.get(&fights.monster_id);
            let at = at.or_else(|| by_name.get(&fights.monster_name));
            if let Some(entry) = at.and_then(|at| entries.get_mut(*at)) {
                entry.record.add(fights);
            }
        }
        Ok(Self { entries })
    }

    pub fn tally(&self) -> Tally {
        let mut tally = Tally::default();
        for Entry { creature, record } in &self.entries {
            tally.discovered += usize::from(record.is_discovered());
            tally.kills += record.kills;
            tally.defeats += record.defeats;
            if creature.is_boss {
                tally.bosses += record.kills;
            }
        }
        tally
    }
}

async fn fights_of(player: &impl Playing) -> Result<Vec<Fights>, DbErr> {
    let (data_id, user_id) = (player.data_id(), player.user_id());
    search!(Battles => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .column_as(Battle::MonsterId, "monster_id")
        .column_as(Battle::MonsterName, "monster_name")
        .column_as(Battle::Won, "won")
        .column_as(Battle::Id.count(), "count")
        .column_as(Battle::DamageDealt.max(), "best")
        .column_as(Battle::DamageDealt.sum(), "dealt")
        .column_as(Battle::DamageTaken.sum(), "taken")
        .column_as(Battle::CoinsEarned.sum(), "coins")
        .column_as(Battle::XpEarned.sum(), "xp")
        .column_as(Battle::CreatedAt.max(), "last")
        .group_by(Battle::MonsterId)
        .group_by(Battle::MonsterName)
        .group_by(Battle::Won)
        .into_model::<Fights>()
        .all(player.db())
        .await
}

/// The first of the server to beat the creature.
pub async fn first_victor(
    player: &impl Playing,
    creature: &Monster,
) -> Result<Option<FirstKill>, DbErr> {
    let (data_id, name) = (player.data_id(), creature.name.as_str());
    search!(FirstKills => GuildId eq data_id, MonsterName eq name)
        .first(player.db())
        .await
}

/// The names of the titles the creature gives, by identifier: to the first who beats it, and
/// to whoever does.
pub async fn titles_of(db: &ADb, creature: &Monster) -> Result<HashMap<String, String>, DbErr> {
    let title_ids = [&creature.first_kill_title_id, &creature.win_title_id];
    let title_ids: Vec<&str> = title_ids.into_iter().filter_map(Option::as_deref).collect();
    if title_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let titles: Vec<(String, String)> = search!(title::Entity => Id in (title_ids))
        .into_select()
        .select_only()
        .columns([title::Column::Id, title::Column::Name])
        .into_tuple()
        .all(db)
        .await?;
    Ok(titles.into_iter().collect())
}

/// The creature the player tracks, when they may still fight it. A target that is gone,
/// switched off or a boss now is forgotten; one above their level is kept, for when they
/// catch up with it.
pub async fn tracked(player: &impl Playing, hunter: &Player) -> Result<Option<Monster>, DbErr> {
    let Some(tracked_id) = hunter.tracked_monster_id.as_deref() else {
        return Ok(None);
    };
    let creature = player.creature(tracked_id).await?;
    let Some(creature) = creature.filter(|creature| !creature.is_boss) else {
        player.track(None).await?;
        return Ok(None);
    };
    // The server changed it since: its own version is the one to track.
    if creature.id != tracked_id {
        player.track(Some(&creature.id)).await?;
    }
    Ok(Some(creature).filter(|creature| creature.may_be_tracked_at(hunter.level)))
}
