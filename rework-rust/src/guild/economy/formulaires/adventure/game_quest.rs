//! `POST /api/dashboard/guilds/{guild_id}/economy/quests`: a quest, from the
//! game's page (`guild::economy::quests::save_quest`). That route writes with the
//! same function as the one of the quests' page: the form is the same.
pub use guild_quests::formulaires::ServerQuest as GameQuest;
