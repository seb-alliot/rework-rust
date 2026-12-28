//! What the pages of the console of Kotbo's own administrators share: its frame, its
//! visitor, its figures. The console goes over every server: it isn't in a server's
//! dashboard, and its frame is `layouts/administration.html`, filled by `console.rs`.
//! Each of its sections is a crate beside this one (`page_administration_<section>`).
//! An address without a page is `not_found.rs`'s.
pub mod busy_hours;
pub mod choices;
pub mod console;
pub mod curves;
pub mod durations;
pub mod figures;
pub mod message_content;
pub mod no_access;
pub mod not_found;
mod routes;
pub mod searched_list;
mod still_figures;
pub mod visit;
pub mod writes;

pub use routes::routes;
