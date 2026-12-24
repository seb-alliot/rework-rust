//! The file of a member and the management of the staff: each draws the other again
//! after a write, so they are compiled together.
pub mod member_case;
mod routes;
pub mod staff_management;

pub use routes::routes;
