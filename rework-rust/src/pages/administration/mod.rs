//! `/admin`: the console of Kotbo's own administrators, over every server. It
//! isn't in a server's dashboard: its frame is `layouts/administration.html`,
//! filled by `console.rs`. The pages not written yet open in the Svelte one.
pub mod activation;
pub mod activity;
pub mod audit;
mod console;
pub mod feedback;
mod figures;
pub mod instances;
mod no_access;
pub mod overview;
mod searched_list;
pub mod security;
pub mod server_sheet;
pub mod servers;
pub mod support_server;
mod visit;
pub mod whitelabel;
pub mod wrapped;
