//! What a member sees of the raid on their own screen (`getRaidPanelState`).
use runique::prelude::*;

use super::{UnderWay, are_on, open_raid, planned_raid};
use entities_games::{rpg_raid::Model as Raid, rpg_raid_team::Model as Team};
use guild_progression::{players::Playing, quests::teams};

pub enum RaidNow {
    Off,
    /// None is open; when the next one will be, if it is planned.
    Waiting(Option<NaiveDateTime>),
    Open(Box<Engaged>),
}

/// A raid under way, and where the member stands in it.
pub struct Engaged {
    pub raid: Raid,
    pub teams: Vec<Team>,
    /// The key and the name of the team of the member.
    pub own: Option<(String, String)>,
    pub assaults_left: i32,
}

impl Engaged {
    /// Their team in the raid, once it struck.
    pub fn own_team(&self) -> Option<&Team> {
        let (key, _) = self.own.as_ref()?;
        self.teams.iter().find(|team| team.team_key == *key)
    }

    pub fn may_strike(&self) -> bool {
        let is_standing = self.own_team().is_none_or(|team| team.remaining_health > 0);
        self.own.is_some() && self.assaults_left > 0 && is_standing
    }
}

pub(super) async fn read(player: &impl Playing) -> Result<RaidNow, DbErr> {
    if !are_on(player.settings()) {
        return Ok(RaidNow::Off);
    }
    let (db, data_id, user_id) = (player.db(), player.data_id(), player.user_id());
    let Some(raid) = open_raid(db, data_id).await? else {
        let next = planned_raid(db, data_id).await?;
        return Ok(RaidNow::Waiting(next.map(|raid| raid.opens_at)));
    };
    let own = teams::of_member(db, player.guild_id(), user_id, &raid.team_mode);
    let allowance = raid.allowance(db, user_id);
    let (teams, own, allowance) = tokio::try_join!(raid.teams(db), own, allowance)?;
    Ok(RaidNow::Open(Box::new(Engaged {
        teams,
        own: own.map(|team| (team.key, team.name)),
        assaults_left: allowance.left(),
        raid,
    })))
}
