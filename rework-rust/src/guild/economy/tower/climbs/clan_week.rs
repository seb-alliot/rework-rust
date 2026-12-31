//! The climbs of the clan tower: who may enter this week, how strong their clan makes them,
//! and what they conquer for it (`clanTowerEntry`, `getClanTowerStatus` and the writes of
//! `rpgClanTowerService.ts`).
use runique::chrono::TimeDelta;
use runique::prelude::*;

use super::{Climbing, Mode, UnderWay, enter::has_played, refused, tower_played::clan_settings_of};
use crate::tower::clan::{Settings, floors_climbed};
use base_database::db::{now, read_column};
use entities_games::{
    rpg_clan_tower_conquest as conquest, rpg_clan_tower_event as week, rpg_clan_tower_room as room,
};
use entities_servers::guild;
use guild_progression::{
    players::Playing,
    quests::teams::{self, Team},
    refusals::Stopped,
};
use guild_rpg::{
    chance::js_numbers::rounded,
    tower::{
        engine::{
            apply_clan_conquests,
            state::{ClimbState, Place},
        },
        numbers::stats::CoreStats,
    },
};

const OPEN: &str = "OPEN";
/// The clans are teams made of the roles of the server, whatever the raids use.
const CLANS: &str = "CLAN";
/// An attempt for each day since the opening, counted from its hour.
const ONE_DAY: TimeDelta = TimeDelta::days(1);

/// What each milestone adds to the attempts begun after it.
const MORE_POTIONS: i32 = 1;
const MORE_HEALTH_PERCENT: i32 = 10;
const MORE_ATTACK_PERCENT: i32 = 10;

/// What the floors climbed by a whole clan give its members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClanBonus {
    /// The milestones reached.
    pub reached: usize,
    pub potions: i32,
    pub health_percent: i32,
    pub attack_percent: i32,
    /// The next milestone, `None` past the last one.
    pub next: Option<i32>,
}

impl ClanBonus {
    pub fn of(total: i64, milestones: [i32; 3]) -> Self {
        let is_reached = |milestone: &&i32| total >= i64::from(**milestone);
        let reached = milestones.iter().filter(is_reached).count();
        let from = |place: usize, gift: i32| if reached >= place { gift } else { 0 };
        Self {
            reached,
            potions: from(1, MORE_POTIONS),
            health_percent: from(2, MORE_HEALTH_PERCENT),
            attack_percent: from(3, MORE_ATTACK_PERCENT),
            next: milestones.get(reached).copied(),
        }
    }

    pub(super) fn strengthen(self, stats: CoreStats) -> CoreStats {
        let more = |number: f64, percent: i32| rounded(number * (1.0 + f64::from(percent) / 100.0));
        CoreStats {
            attack: more(stats.attack, self.attack_percent),
            max_health: more(stats.max_health, self.health_percent),
            ..stats
        }
    }
}

/// The clan tower as a player finds it while it is open.
pub struct ClanWeek {
    pub name: String,
    pub event: week::Model,
    /// Their clan, `None` for who has none.
    pub clan: Option<Team>,
    /// The floors the members of the clan climbed in all, and what they are worth.
    pub total_floors: i64,
    pub bonus: ClanBonus,
    /// The key of the attempt of the day, and when the next one comes: `None` when the week
    /// ends before.
    pub attempt: String,
    pub next: Option<NaiveDateTime>,
}

impl ClanWeek {
    /// `None` when the clan tower is closed, or the clans of the server are off.
    pub async fn of(player: &impl Playing) -> Result<Option<Self>, DbErr> {
        let (db, guild_id) = (player.db(), player.guild_id());
        let has_clans = read_column::<guild::Entity, bool>(
            db,
            guild::Column::ClansEnabled,
            (guild::Column::Id, guild_id),
        );
        let row = clan_settings_of(db, guild_id);
        let at = now();
        let event = search!(week::Entity =>
            GuildId eq player.data_id(), Status eq OPEN, StartsAt lte at, EndsAt gt at,
            desc StartsAt)
        .first(db);
        let (has_clans, row, event) = tokio::try_join!(has_clans, row, event)?;
        let settings = Settings::of(row.as_ref());
        let (Some(true), true, Some(event)) = (has_clans, settings.enabled, event) else {
            return Ok(None);
        };
        let clan = teams::of_member(db, guild_id, player.user_id(), CLANS).await?;
        let total_floors = match &clan {
            Some(clan) => {
                let climbed = floors_climbed(db, &event.id).await?;
                climbed.get(&clan.key).copied().unwrap_or(0)
            }
            None => 0,
        };
        let days = Ord::max(0, (at - event.starts_at).num_days());
        let next = event.starts_at + ONE_DAY * i32::try_from(days + 1).unwrap_or(i32::MAX);
        Ok(Some(Self {
            name: settings.name.to_string(),
            bonus: ClanBonus::of(total_floors, settings.milestones),
            attempt: format!("clan:{}:{days}", event.id),
            next: Some(next).filter(|next| *next < event.ends_at),
            clan,
            total_floors,
            event,
        }))
    }

    /// Whether the player already climbed today.
    pub async fn is_played(&self, player: &impl Playing) -> Result<bool, DbErr> {
        let climber = player.climber().await?;
        has_played(player.db(), &climber.id, Mode::Clan, &self.attempt).await
    }

    /// The same, for who asks to enter; the identifier of their clan with it.
    pub(super) async fn to_enter(player: &impl Playing) -> Result<(Self, String), Stopped> {
        let open = Self::of(player).await?;
        let mut open = open.ok_or_else(|| refused("tower_refused_clan_closed"))?;
        let clan = open.clan.take();
        let clan = clan.ok_or_else(|| refused("tower_refused_clan_none"))?;
        Ok((open, clan.key))
    }
}

/// Whether nothing can be conquered in this week any more.
pub(super) async fn is_over(db: &ADb, event_id: Option<&str>) -> Result<bool, DbErr> {
    let Some(event_id) = event_id else {
        return Ok(true);
    };
    let open = search!(week::Entity => Id eq event_id, Status eq OPEN, EndsAt gt now());
    Ok(open.count(db).await? == 0)
}

/// Puts on the floor just reached what the clan already conquered there. Always done on a
/// new floor: what stayed from the one before would open its exit without a fight.
pub(super) async fn put_conquests(
    db: &ADb,
    event_id: &str,
    clan_id: &str,
    floor: i32,
    climb: &mut ClimbState,
) {
    let Some(place) = &climb.map else {
        return;
    };
    let print = place.layout.print();
    let was_empty = place.conquered.is_empty();
    let conquered = search!(room::Entity =>
        EventId eq event_id, ClanId eq clan_id, Floor eq floor, LayoutKey eq print)
    .into_select()
    .select_only()
    .column(room::Column::RoomId)
    .into_tuple::<String>()
    .all(db)
    .await;
    let conquered = conquered.unwrap_or_else(|error| {
        tracing::warn!(%error, event_id, "salles conquises de la Tour de clan non chargées");
        Vec::new()
    });
    if !(was_empty && conquered.is_empty()) {
        apply_clan_conquests(climb, &conquered);
    }
}

/// The rooms of the floor an action just conquered: an opponent beaten on the spot, or the
/// exit when it made the player climb.
fn conquered_rooms(before: &Place, after: &ClimbState, has_climbed: bool) -> Vec<String> {
    if has_climbed {
        let exit = before.layout.exit().map(|exit| exit.id.clone());
        let is_new = |id: &String| !before.conquered.contains(id);
        return exit.into_iter().filter(is_new).collect();
    }
    let cleared = after.map.iter().flat_map(|place| &place.cleared);
    cleared
        .filter(|id| !before.cleared.contains(*id))
        .filter(|id| {
            let room = before.layout.room(id);
            room.is_some_and(|room| room.kind.is_conquerable())
        })
        .cloned()
        .collect()
}

/// Writes for the clan what the action conquered on `floor`, the one it was played on. The
/// first member there takes it; the action is played whatever happens here.
pub(super) async fn record(db: &ADb, played: &UnderWay, before: &ClimbState, floor: i32) {
    let run = &played.run;
    let (Some(event_id), Some(clan_id)) = (&run.clan_event_id, &run.clan_id) else {
        return;
    };
    let floors = before.floors_cleared + 1..=played.climb.floors_cleared;
    let has_climbed = !floors.is_empty();
    let place = before.map.as_ref();
    let rooms = place.map_or_else(Vec::new, |place| {
        conquered_rooms(place, &played.climb, has_climbed)
    });
    if !has_climbed && rooms.is_empty() {
        return;
    }
    let print = place.map(|place| place.layout.print()).unwrap_or_default();
    let floors = floors.map(|floor| conquest::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        event_id: Set(event_id.clone()),
        clan_id: Set(clan_id.clone()),
        floor: Set(floor),
        user_id: Set(run.user_id.clone()),
        conquered_at: Set(now()),
    });
    let rooms = rooms.into_iter().map(|room_id| room::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        event_id: Set(event_id.clone()),
        clan_id: Set(clan_id.clone()),
        floor: Set(floor),
        layout_key: Set(print.clone()),
        room_id: Set(room_id),
        user_id: Set(run.user_id.clone()),
        conquered_at: Set(now()),
    });
    let written = async {
        if is_over(db, Some(event_id)).await? {
            return Ok(());
        }
        conquest::Entity::insert_many(floors)
            .on_conflict_do_nothing_on([
                conquest::Column::EventId,
                conquest::Column::ClanId,
                conquest::Column::Floor,
            ])
            .exec_without_returning(db)
            .await?;
        let place = [
            room::Column::EventId,
            room::Column::ClanId,
            room::Column::Floor,
            room::Column::LayoutKey,
            room::Column::RoomId,
        ];
        room::Entity::insert_many(rooms)
            .on_conflict_do_nothing_on(place)
            .exec_without_returning(db)
            .await?;
        Ok::<(), DbErr>(())
    };
    if let Err(error) = written.await {
        tracing::warn!(%error, event_id, "conquêtes de la Tour de clan non enregistrées");
    }
}
