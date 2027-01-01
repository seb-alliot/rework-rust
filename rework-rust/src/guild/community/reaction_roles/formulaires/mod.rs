//! The menus of roles: `/dashboard/{guild_id}/reaction-roles`.
mod activity_rule;
mod role_menu;

pub use activity_rule::ActivityRule;
pub use role_menu::{LONGEST_LABEL, MOST_BUTTONS, RoleMenu, free_button};
