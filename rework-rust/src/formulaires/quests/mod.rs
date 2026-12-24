//! The quests of a server: `/dashboard/{guild_id}/quests`.
mod quest_form;
mod server_quest;

pub use quest_form::{MOST_REWARDS, QuestForm, REWARDS};
pub use server_quest::ServerQuest;
