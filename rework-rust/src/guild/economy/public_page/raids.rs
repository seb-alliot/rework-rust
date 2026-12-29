//! The raid under way or the next one, what each team left of the boss, and
//! how the last raid went.
use runique::chrono::TimeDelta;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    answers::{ClanRaid, Recap, RecapTeam, ShownRaid, ShownStriker},
    people::{PICTURE, unknown_adventurer},
};
use crate::raids::raid::strikers_of;
use base_discord_people::present_members::{Known, known_members};
use base_writing::format::iso_date;
use entities_games::{rpg_raid as raid, rpg_raid_team as team};

/// The last raid is news for a day.
const RECAP_SHOWN: TimeDelta = TimeDelta::hours(24);

#[derive(Default)]
pub struct Raids {
    /// The one under way, else the next one.
    current: Option<raid::Model>,
    /// The teams of the one under way.
    teams: Vec<team::Model>,
    pub recap: Option<Recap>,
}

impl Raids {
    pub async fn read(db: &ADb, guild_id: &str, data_id: &str) -> Result<Self, DbErr> {
        let raids = |status: &str| search!(raid::Entity => GuildId eq data_id, Status eq status);
        let open = raids("OPEN").order_by_desc(raid::Column::OpensAt).first(db);
        let next = raids("SCHEDULED")
            .order_by_asc(raid::Column::OpensAt)
            .first(db);
        let (open, next, recap) = tokio::try_join!(open, next, recap(db, guild_id, data_id))?;
        let teams = match &open {
            Some(open) => {
                search!(team::Entity => RaidId eq open.id.as_str())
                    .all(db)
                    .await?
            }
            None => Vec::new(),
        };
        Ok(Self {
            current: open.or(next),
            teams,
            recap,
        })
    }

    pub fn shown(&self) -> Option<ShownRaid> {
        let raid = self.current.as_ref()?;
        Some(ShownRaid {
            status: raid.status.clone(),
            team_mode: raid.team_mode.clone(),
            boss_name: raid.boss_name.clone(),
            boss_level: raid.boss_level,
            opens_at: iso_date(&raid.opens_at),
            closes_at: iso_date(&raid.closes_at),
        })
    }

    pub fn of_clan(&self, clan_id: &str) -> Option<ClanRaid> {
        let team = self.teams.iter().find(|team| team.team_key == clan_id)?;
        Some(ClanRaid {
            remaining: Ord::max(0, team.remaining_health),
            total: team.total_health,
            defeated: team.defeated_at.is_some(),
        })
    }
}

async fn recap(db: &ADb, guild_id: &str, data_id: &str) -> Result<Option<Recap>, DbErr> {
    let since = (Utc::now() - RECAP_SHOWN).naive_utc();
    let last = search!(raid::Entity =>
        GuildId eq data_id, Status eq "RESOLVED", ResolvedAt gte since, desc ResolvedAt)
    .first(db)
    .await?;
    let Some(last) = last else {
        return Ok(None);
    };
    let teams = search!(team::Entity =>
        RaidId eq last.id.as_str(), asc RemainingHealth, asc TeamName)
    .all(db);
    let (teams, strikers) = tokio::try_join!(teams, strikers_of(db, &last.id))?;
    let user_ids: Vec<&str> = strikers
        .iter()
        .map(|(user_id, ..)| user_id.as_str())
        .collect();
    let known = known_members(db, guild_id, &user_ids, PICTURE).await?;
    let teams = teams.into_iter().map(|team| RecapTeam {
        team_name: team.team_name,
        total_health: team.total_health,
        remaining_health: team.remaining_health,
        defeated: team.defeated_at.is_some(),
    });
    let strikers = strikers.into_iter().map(|(user_id, damage, assaults)| {
        let who = known.get(&user_id);
        let name = who.and_then(Known::shown_here).map(str::to_string);
        ShownStriker {
            display_name: name.unwrap_or_else(|| unknown_adventurer(&user_id)),
            avatar_url: who.and_then(Known::picture_here).map(str::to_string),
            damage: damage.unwrap_or(0),
            assaults,
            user_id,
        }
    });
    Ok(Some(Recap {
        boss_name: last.boss_name,
        boss_emoji: last.boss_emoji,
        boss_level: last.boss_level,
        resolved_at: last.resolved_at.as_ref().map(iso_date),
        teams: teams.collect(),
        strikers: strikers.collect(),
    }))
}
