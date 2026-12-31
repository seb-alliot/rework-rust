//! The war of the teams: what the game alone brought to the clans of a server, or how far
//! its guilds of the game are, as the server chose.
use std::cmp::Reverse;

use runique::{
    chrono::{Datelike, Local, TimeDelta, TimeZone},
    prelude::*,
    sea_orm::Condition,
};

use super::{member_counts, roster};
use base_database::{data_server::data_server, server_part::ServerPart};
use base_redis::role_sizes;
use base_writing::name_order::place_of;
use entities_community_life::clan_contribution_event::{Column as Gain, Entity as Gains};
use entities_games::rpg_guild::Entity as Guilds;
use guild_progression::{
    characters::GUILDS,
    clans::{ServerClans, WHOLE_CLAN, contributions::source, main_account, of_server},
    players::Playing,
    quests::teams::{Team, of_member},
};

/// The points the game gives. With those of the messages or the bets, who talks the most
/// would win the war.
const SOURCES: [&str; 9] = [
    source::RPG_MOB,
    source::RPG_BOSS,
    source::RPG_ITEM,
    source::RPG_QUEST,
    source::RPG_RAID,
    source::RPG_FIRST_KILL,
    source::RPG_FISHBOOK,
    source::RPG_TOWER,
    source::RPG_TOWER_CLAN,
];
const SHOWN_TEAMS: usize = 10;
const SHOWN_FIGHTERS: usize = 5;
/// The level of a guild comes before its experience.
const LEVEL_WORTH: i64 = 1_000_000;

/// Since when the points of the clans count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    Season,
    Week,
}

/// Why there is no war on a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    /// The clans are off.
    Clans,
    /// The game gives nothing to the clans.
    Bridge,
    /// The guilds of the game are off.
    Guilds,
}

pub enum War {
    Closed(Closed),
    Open(Front),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Between {
    Clans { season: i32 },
    Guilds,
}

pub struct Standing {
    pub key: String,
    pub name: String,
    pub points: i64,
    /// Zero for a clan, which has none.
    pub level: i32,
    pub members: i64,
}

/// The team of who looks.
pub struct OwnTeam {
    pub key: String,
    pub name: String,
    /// From one, among all the teams.
    pub rank: usize,
    /// The points that separate it from the first one.
    pub gap: i64,
    /// What they brought themselves; their level between guilds.
    pub points: i64,
    /// Who brought the most, or the strongest of a guild.
    pub best: Vec<(String, i64)>,
}

pub struct Front {
    pub between: Between,
    /// The first ones.
    pub standings: Vec<Standing>,
    pub own: Option<OwnTeam>,
}

pub async fn read(player: &impl Playing, scope: Scope) -> Result<War, DbErr> {
    let settings = player.settings();
    if settings.raid_team_mode == GUILDS {
        if !settings.guilds_enabled {
            return Ok(War::Closed(Closed::Guilds));
        }
        return Ok(War::Open(between_guilds(player).await?));
    }
    let server = ServerClans::of_server(player.db(), player.guild_id()).await?;
    let Some(server) = server.filter(|server| server.clans_enabled) else {
        return Ok(War::Closed(Closed::Clans));
    };
    // The points would stay those of another time.
    if !server.clan_points_from_rpg {
        return Ok(War::Closed(Closed::Bridge));
    }
    let season = server.current_clan_season;
    Ok(War::Open(between_clans(player, season, scope).await?))
}

/// The team that gets what the player gains, `None` when nobody does.
pub async fn team_of(player: &impl Playing) -> Result<Option<Team>, DbErr> {
    let mode = &player.settings().raid_team_mode;
    of_member(player.db(), player.guild_id(), player.user_id(), mode).await
}

trait Ranked {
    /// Puts the best first and keeps those that are shown. Gives where `team` is among them
    /// all, `None` when it isn't there.
    fn rank(&mut self, team: Option<Team>) -> Option<OwnTeam>;
}

impl Ranked for Vec<Standing> {
    fn rank(&mut self, team: Option<Team>) -> Option<OwnTeam> {
        self.sort_by_cached_key(|one| (Reverse(one.points), place_of(&one.name)));
        // Bot: the rank was looked for among the ten shown. The eleventh team was told it
        // was #0 and led the war.
        let own = team.and_then(|team| {
            let at = self.iter().position(|one| one.key == team.key)?;
            Some(OwnTeam {
                key: team.key,
                name: team.name,
                rank: at + 1,
                gap: self.first()?.points - self[at].points,
                points: 0,
                best: Vec::new(),
            })
        });
        self.truncate(SHOWN_TEAMS);
        own
    }
}

impl OwnTeam {
    /// What `user_id` brought, and the first of its `members`, already in order.
    fn count(&mut self, mut members: Vec<(String, i64)>, user_id: &str) {
        let own = members.iter().find(|(member, _)| member == user_id);
        self.points = own.map_or(0, |(_, points)| *points);
        members.truncate(SHOWN_FIGHTERS);
        self.best = members;
    }
}

/// Monday at midnight, on the clock of the machine.
fn week_start() -> Option<NaiveDateTime> {
    let today = Local::now().date_naive();
    let monday = today - TimeDelta::days(today.weekday().num_days_from_monday().into());
    let midnight = monday.and_hms_opt(0, 0, 0)?;
    let instant = |at: NaiveDateTime| Local.from_local_datetime(&at).earliest();
    // The clocks may skip it.
    let start = instant(midnight).or_else(|| instant(midnight + TimeDelta::hours(1)))?;
    Some(start.naive_utc())
}

async fn between_clans(player: &impl Playing, season: i32, scope: Scope) -> Result<Front, DbErr> {
    let (db, guild_id) = (player.db(), player.guild_id());
    let data_id = data_server(db, guild_id).await;
    let since = (scope == Scope::Week).then(week_start).flatten();
    let counted = Condition::all()
        .add(Gain::GuildId.eq(data_id.as_str()))
        .add(Gain::Season.eq(season))
        .add(Gain::Source.is_in(SOURCES))
        .add_option(since.map(|since| Gain::CreatedAt.gte(since)));

    let totals = Gains::find()
        .select_only()
        .column(Gain::ClanId)
        .column_as(Gain::Amount.sum(), "points")
        .filter(counted.clone())
        .group_by(Gain::ClanId)
        .into_tuple::<(String, Option<i64>)>()
        .all(db);
    let (clans, totals, team) = tokio::try_join!(of_server(db, &data_id), totals, team_of(player))?;
    let totals: HashMap<String, Option<i64>> = totals.into_iter().collect();
    let sizes = role_sizes::of_server(player.engine(), guild_id).await;
    let sizes = sizes.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "effectifs des clans illisibles");
        HashMap::new()
    });
    // A clan that brought nothing back stays, at zero: it is only late.
    let mut standings: Vec<Standing> = clans
        .into_iter()
        .map(|clan| Standing {
            points: totals.get(&clan.id).copied().flatten().unwrap_or_default(),
            level: 0,
            members: sizes.get(&clan.role_id).copied().unwrap_or_default(),
            key: clan.id,
            name: clan.name,
        })
        .collect();
    let mut own = standings.rank(team);
    if let Some(own) = &mut own {
        let fighters = Gains::find()
            .select_only()
            .column(Gain::UserId)
            .column_as(Gain::Amount.sum(), "points")
            .filter(counted)
            .filter(Gain::ClanId.eq(own.key.as_str()))
            // Bot: the prize of a whole clan was shown as one of its members.
            .filter(Gain::UserId.ne(WHOLE_CLAN))
            .group_by(Gain::UserId)
            .into_tuple::<(String, Option<i64>)>()
            .all(db);
        // Bot: what a second account brings goes to the first one, and it was told it had
        // brought nothing.
        let account = main_account(db, &data_id, player.user_id());
        let (fighters, account) = tokio::try_join!(fighters, account)?;
        let mut fighters: Vec<(String, i64)> = fighters
            .into_iter()
            .map(|(user_id, points)| (user_id, points.unwrap_or_default()))
            .filter(|(_, points)| *points > 0)
            .collect();
        fighters.sort_by_key(|(_, points)| Reverse(*points));
        own.count(fighters, &account);
    }
    Ok(Front {
        between: Between::Clans { season },
        standings,
        own,
    })
}

async fn between_guilds(player: &impl Playing) -> Result<Front, DbErr> {
    let (db, data_id) = (player.db(), player.data_id());
    let guilds = search!(Guilds => GuildId eq data_id).all(db);
    let (guilds, members, team) =
        tokio::try_join!(guilds, member_counts(db, data_id), team_of(player))?;
    let mut standings: Vec<Standing> = guilds
        .into_iter()
        .map(|guild| Standing {
            points: i64::from(guild.level) * LEVEL_WORTH + i64::from(guild.xp),
            level: guild.level,
            members: members.get(&guild.id).copied().unwrap_or_default(),
            key: guild.id,
            name: guild.name,
        })
        .collect();
    let mut own = standings.rank(team);
    if let Some(own) = &mut own {
        let members = roster(db, &own.key).await?;
        let members = members
            .into_iter()
            .map(|(user_id, level)| (user_id, i64::from(level)));
        own.count(members.collect(), player.user_id());
    }
    Ok(Front {
        between: Between::Guilds,
        standings,
        own,
    })
}
