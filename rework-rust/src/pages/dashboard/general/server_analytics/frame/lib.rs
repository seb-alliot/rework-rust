//! What the views of a server's statistics share: what the bot answers, the filters of the
//! page, the cards and their curves, the overview the other views start from, and the
//! list of the sections. Each group of views is a crate beside this one
//! (`server_analytics_<group>`), and `page_server_analytics` puts them together.
pub mod advanced;
pub mod answers;
pub mod drawing;
pub mod filters;
pub mod invitations;
pub mod overview;
pub mod sections;

pub const PATH: &str = "/analytics";
