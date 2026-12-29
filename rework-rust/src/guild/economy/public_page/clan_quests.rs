//! The quests the clans run together, and where each clan is in the window
//! running now. Those of the guilds of the game are left out.
use runique::{prelude::*, utils::aliases::ADb};

use super::answers::{Progress, ShownQuest};
use crate::rewards::quests::window_key;
use entities_games::{
    rpg_quest::{self as quest, RpgQuestScope},
    rpg_quest_team_progress as progress,
};

const CLANS: &str = "CLAN";

#[derive(Default)]
pub struct ClanQuests {
    quests: Vec<quest::Model>,
    /// By quest and clan, in the window of the quest.
    progress: HashMap<(String, String), progress::Model>,
    read_at: DateTime<Utc>,
}

impl ClanQuests {
    pub async fn read(db: &ADb, data_id: &str) -> Result<Self, DbErr> {
        let read_at = Utc::now();
        let quests = search!(quest::Entity =>
            GuildId eq data_id, Enabled eq true, Scope eq RpgQuestScope::Team, TeamMode eq CLANS,
            asc Name)
        .all(db)
        .await?;
        let windows: HashMap<&str, String> = quests
            .iter()
            .map(|quest| (quest.id.as_str(), window_key(quest.window_hours, read_at)))
            .collect();
        let rows = if quests.is_empty() {
            Vec::new()
        } else {
            let quest_ids: Vec<&str> = windows.keys().copied().collect();
            let keys: HashSet<&str> = windows.values().map(String::as_str).collect();
            let keys: Vec<&str> = keys.into_iter().collect();
            search!(progress::Entity => QuestId in (quest_ids), WindowKey in (keys))
                .all(db)
                .await?
        };
        // Quests of another length may have a window of the same number.
        let current = rows
            .into_iter()
            .filter(|row| windows.get(row.quest_id.as_str()) == Some(&row.window_key))
            .map(|row| ((row.quest_id.clone(), row.team_key.clone()), row));
        let progress = current.collect();
        Ok(Self {
            quests,
            progress,
            read_at,
        })
    }

    pub fn shown(&self) -> Vec<ShownQuest> {
        let quests = self.quests.iter();
        quests
            .map(|quest| ShownQuest::of(quest, self.read_at))
            .collect()
    }

    /// Where the clan is in each quest, in their order.
    pub fn of_clan(&self, clan_id: &str) -> Vec<Progress> {
        let quests = self.quests.iter().map(|quest| {
            let row = self.progress.get(&(quest.id.clone(), clan_id.to_string()));
            Progress {
                quest_id: quest.id.clone(),
                current: row.map_or(0, |row| row.current),
                target: quest.target,
                completed: row.is_some_and(|row| row.completed_at.is_some()),
            }
        });
        quests.collect()
    }
}
