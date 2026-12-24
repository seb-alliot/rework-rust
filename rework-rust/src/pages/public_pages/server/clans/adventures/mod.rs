//! The raid, the quests and the players of the RPG, as
//! `components/public_server/adventures.html` shows them.
mod quests_and_players;
mod raids;

use runique::prelude::*;

use super::answer::{ClanRaid, Raid, Rpg, RpgClan};
use pages_core::dashboard::shared::writing::translated_texts::{text, text_with};

pub use quests_and_players::{QuestBar, QuestShown, SoloShown, quest_bars};
pub use raids::{RaidBar, RaidShown, RecapShown};

/// What the lists shared by `/rpg` and `/clan-rpg` say.
pub const TEXTS: &[&str] = &[
    "rpg_public_no_clan",
    "rpg_public_quest_done",
    "rpg_public_refresh",
    "rpg_public_solo_quests",
    "rpg_public_solo_title",
];

/// The time left in a sentence, kept by `js/shared/server_page.js`.
#[derive(Clone, Serialize)]
pub struct Clock {
    until: String,
    /// With its `{time}`.
    sentence: String,
    over: String,
}

impl Clock {
    fn of(date: &DateTime<Utc>, name: &str) -> Self {
        let now = text("rpg_public_now");
        Self {
            until: date.to_rfc3339(),
            sentence: text(name),
            over: text_with(name, &[("time", &now)]),
        }
    }
}

/// How the clans do together.
#[derive(Serialize)]
pub struct Summary {
    engaged: String,
    /// Only while the clans fight a raid each on their side.
    bosses_down: Option<String>,
}

impl RpgClan {
    /// They touched the raid, or a quest.
    fn is_engaged(&self) -> bool {
        let touched = |raid: &ClanRaid| raid.defeated || raid.remaining < raid.total;
        self.raid.as_ref().is_some_and(touched)
            || self.quests.iter().any(|quest| quest.current > 0.0)
    }
}

impl Rpg {
    pub fn raid_of_clans(&self) -> Option<&Raid> {
        self.raid.as_ref().filter(|raid| raid.opposes_clans())
    }

    pub fn summary(&self) -> Summary {
        let engaged = self.clans.iter().filter(|clan| clan.is_engaged()).count();
        let is_down = |clan: &&RpgClan| clan.raid.as_ref().is_some_and(|raid| raid.defeated);
        let down = self.clans.iter().filter(is_down).count();
        Summary {
            engaged: text_with(
                "rpg_public_summary",
                &[
                    ("engaged", &engaged.to_string()),
                    ("total", &self.clans.len().to_string()),
                ],
            ),
            bosses_down: (down > 0 && self.raid_of_clans().is_some())
                .then(|| text_with("rpg_public_summary_bosses", &[("count", &down.to_string())])),
        }
    }
}
