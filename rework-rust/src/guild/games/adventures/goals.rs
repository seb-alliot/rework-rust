//! The quests under way, as a player follows them (`getMemberQuests` of
//! `rpgQuestService.ts`). Their campaign is in `guild_progression::objectives`.
use runique::prelude::*;

use entities_games::{
    rpg_quest::{Entity as Quests, Model as Quest, RpgQuestScope},
    rpg_quest_progress as own, rpg_quest_team_progress as shared,
};
use guild_economy::rewards::quests::{window_end, window_key};
use guild_progression::{
    players::Playing,
    quests::{
        PAID, done_among,
        teams::{Team, of_member},
    },
};

const GUILDS: &str = "RPG_GUILD";
const CLANS: &str = "CLAN";

/// A quest, and where the player or their team is in it.
pub struct Followed {
    pub quest: Quest,
    pub current: i32,
    /// The name of the team that runs it together, `None` for a quest of their own.
    pub team: Option<String>,
    pub ends_at: NaiveDateTime,
    /// Whether it was rewarded.
    pub is_paid: bool,
    /// Whether it waits for another quest, and counts nothing yet.
    pub is_locked: bool,
}

impl Followed {
    pub const fn is_done(&self) -> bool {
        self.current >= self.quest.target
    }

    /// How far it is, 1 once done.
    pub fn share(&self) -> f64 {
        f64::from(self.current) / f64::from(Ord::max(1, self.quest.target))
    }
}

trait TeamQuest {
    /// Whether the guilds of the game run it, and not the clans.
    fn is_of_guilds(&self) -> bool;
}

impl TeamQuest for Quest {
    fn is_of_guilds(&self) -> bool {
        self.team_mode == GUILDS
    }
}

/// The teams of the player: their clan, and their guild of the game.
#[derive(Default)]
struct Teams {
    clan: Option<Team>,
    guild: Option<Team>,
}

impl Teams {
    async fn of(player: &impl Playing, quests: &[Quest]) -> Result<Self, DbErr> {
        let (db, guild_id, user_id) = (player.db(), player.guild_id(), player.user_id());
        let asked = |of_guilds: bool| {
            let mut quests = quests.iter();
            quests.any(|quest| {
                quest.scope == RpgQuestScope::Team && quest.is_of_guilds() == of_guilds
            })
        };
        let (clans_asked, guilds_asked) = (asked(false), asked(true));
        let mut teams = Self::default();
        if clans_asked {
            teams.clan = of_member(db, guild_id, user_id, CLANS).await?;
        }
        if guilds_asked {
            teams.guild = of_member(db, guild_id, user_id, GUILDS).await?;
        }
        Ok(teams)
    }

    fn running(&self, quest: &Quest) -> Option<&Team> {
        let team = if quest.is_of_guilds() {
            &self.guild
        } else {
            &self.clan
        };
        team.as_ref()
    }
}

/// The quests under way for the player and their teams, by name. Those of a team they
/// don't have are left out.
pub async fn followed(player: &impl Playing) -> Result<Vec<Followed>, DbErr> {
    let (db, data_id, user_id) = (player.db(), player.data_id(), player.user_id());
    let at = Utc::now();
    let mut quests = search!(Quests => GuildId eq data_id, Enabled eq true, asc Name)
        .all(db)
        .await?;
    let today = at.naive_utc();
    quests.retain(|quest| {
        quest.active_from.is_none_or(|from| from <= today)
            && quest.active_until.is_none_or(|until| until > today)
    });
    if quests.is_empty() {
        return Ok(Vec::new());
    }
    let (teams, done) =
        tokio::try_join!(Teams::of(player, &quests), done_among(db, user_id, &quests),)?;

    let windows: HashMap<&str, String> = quests
        .iter()
        .map(|quest| (quest.id.as_str(), window_key(quest.window_hours, at)))
        .collect();
    let quest_ids: Vec<&str> = windows.keys().copied().collect();
    let keys: HashSet<&str> = windows.values().map(String::as_str).collect();
    let keys: Vec<&str> = keys.into_iter().collect();
    let team_keys = [&teams.clan, &teams.guild].into_iter().flatten();
    let team_keys: Vec<&str> = team_keys.map(|team| team.key.as_str()).collect();
    // The key of the team is empty for what a member does alone.
    let own = search!(own::Entity =>
        UserId eq user_id, TeamKey eq "", QuestId in (quest_ids), WindowKey in (keys))
    .all(db);
    let shared = async {
        if team_keys.is_empty() {
            return Ok(Vec::new());
        }
        search!(shared::Entity =>
            TeamKey in (team_keys), QuestId in (quest_ids), WindowKey in (keys))
        .all(db)
        .await
    };
    let (own, shared) = tokio::try_join!(own, shared)?;
    // Quests of another length may have a window of the same number.
    let is_current = |quest_id: &str, key: &str| {
        let window = windows.get(quest_id);
        window.is_some_and(|window| window == key)
    };
    let own = own
        .into_iter()
        .filter(|row| is_current(&row.quest_id, &row.window_key))
        .map(|row| {
            (
                (row.quest_id, row.team_key),
                (row.current, row.status == PAID),
            )
        });
    let shared = shared
        .into_iter()
        .filter(|row| is_current(&row.quest_id, &row.window_key))
        .map(|row| {
            (
                (row.quest_id, row.team_key),
                (row.current, row.rewarded_at.is_some()),
            )
        });
    let progress: HashMap<(String, String), (i32, bool)> = own.chain(shared).collect();

    let followed = quests.into_iter().filter_map(|quest| {
        let team = match quest.scope {
            RpgQuestScope::Member => None,
            RpgQuestScope::Team => Some(teams.running(&quest)?),
        };
        let key = team.map_or_else(String::new, |team| team.key.clone());
        let reached = progress.get(&(quest.id.clone(), key));
        let (current, is_paid) = reached.copied().unwrap_or_default();
        let awaited = quest.prerequisite_quest_id.as_ref();
        Some(Followed {
            current,
            is_paid,
            is_locked: awaited
                .is_some_and(|awaited| !awaited.is_empty() && !done.contains(awaited)),
            team: team.map(|team| team.name.clone()),
            ends_at: window_end(quest.window_hours, at),
            quest,
        })
    });
    Ok(followed.collect())
}
