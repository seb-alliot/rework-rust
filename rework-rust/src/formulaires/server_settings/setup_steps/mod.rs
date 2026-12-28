//! What the steps of the setup of a server send: `/dashboard/{guild_id}/onboarding`.
//! Each form is drawn hidden, filled by the script of its step, but for the rules.
mod chosen_rules;
mod first_drops;
mod first_levels;
mod greeting;
mod kept_logs;
mod new_channel;
mod setup_code;
mod staff;
mod ticket_reasons;

pub use chosen_rules::{ChosenRules, RULES};
pub use first_drops::FirstDrops;
pub use first_levels::FirstLevels;
pub use greeting::SetupGreeting;
pub use kept_logs::KeptLogs;
pub use new_channel::NewChannel;
pub use setup_code::SetupCode;
pub use staff::{ServerStaff, StaffLadder};
pub use ticket_reasons::TicketReasons;
