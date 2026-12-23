//! `/api/dashboard/guilds/{guild_id}/reaction-roles`: the messages whose
//! buttons give roles. Publishing them is the bot's.
pub mod menus;
pub mod presets;

/// The module, and its section.
const REACTION_ROLES: &str = "reaction_roles";
