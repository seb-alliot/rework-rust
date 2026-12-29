//! What a server shows to anyone: the look of its public pages, the widgets of
//! its website, its icon, and what a link to a page says of it.
pub mod embedded_widget;
pub mod featured_icon;
pub mod formulaires;
pub mod link_previews;
mod routes;
pub mod theme;

pub use routes::routes;
