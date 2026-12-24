//! What a server runs: `/dashboard/{guild_id}/modules`. Written by hand: the bot
//! turns the modules on and off, with those they need.
mod applied_modules;
mod module_switch;

pub use applied_modules::{AppliedModules, MODULE_PRESETS};
pub use module_switch::ModuleSwitch;
