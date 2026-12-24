//! `POST /api/dashboard/guilds/{guild_id}/economy/quests`: a quest, from the
//! game's page (`guild::economy::quests::write`). That route writes with the
//! same function as the one of the quests' page: the form is the same.
pub use crate::formulaires::quests::ServerQuest as GameQuest;
