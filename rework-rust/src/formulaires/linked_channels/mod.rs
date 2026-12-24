//! The channels linked across servers: `/dashboard/{guild_id}/channel-links`.
mod link_content;
mod link_switch;
mod member_settings;
mod new_link;
mod new_member;

pub use link_content::LinkContent;
pub use link_switch::LinkSwitch;
pub use member_settings::MemberSettings;
pub use new_link::{CREATED, NewChannelLink};
pub use new_member::NewMember;
