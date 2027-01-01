//! `/dashboard/{guild_id}/network`: the network of servers.
mod attached_server;
mod member_grade;
mod network_name;

pub use attached_server::AttachedServer;
pub use member_grade::MemberGrade;
pub use network_name::NetworkName;
