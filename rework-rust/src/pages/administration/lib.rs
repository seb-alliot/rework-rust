//! `/admin`: the console of Kotbo's own administrators, over every server. It
//! isn't in a server's dashboard: its frame is `layouts/administration.html`,
//! filled by `layout/console.rs`. An address without a page is `layout/not_found.rs`'s.
pub mod analytics;
pub mod communication;
mod layout;
pub mod moderation;
pub mod overview;
mod routes;
pub mod servers;
pub mod supervision;

pub use routes::routes;
