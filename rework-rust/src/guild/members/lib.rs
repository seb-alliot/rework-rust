//! The members of a server: the sheet of each, the accounts one person holds,
//! and those who stopped showing up. Also the list of them all, and who each
//! one is.
pub mod directory;
pub mod double_accounts;
pub mod formulaires;
pub mod invites;
pub mod member_file;
mod routes;
pub mod staff_actions;
pub mod verification;

pub use routes::routes;
