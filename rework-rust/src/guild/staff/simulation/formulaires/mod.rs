//! The simulator that trains moderators:
//! `/dashboard/{guild_id}/security/filters/simulator`.
mod scenario;
mod simulator_settings;

pub use scenario::Scenario;
pub use simulator_settings::SimulatorSettings;
