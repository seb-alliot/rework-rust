//! The server of the staff: `/dashboard/{guild_id}/staff-server`.
mod link_settings;
mod new_link;
mod role_mapping;

pub use link_settings::LinkSettings;
pub use new_link::NewLink;
pub use role_mapping::RoleMapping;
