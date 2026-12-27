//! What the staff did, what happened on Discord, what changed in the server and what its
//! AutoMod stopped: one list, filtered, by day or by member.
mod activity_strip;
pub mod address;
mod aliases;
mod changes;
mod counting;
mod days;
pub mod desk;
mod entries;
mod entry_detail;
pub mod export;
mod filter_menus;
mod module_pages;
mod part_names;
mod parts;
mod presets;
pub mod reading;
pub mod saved_views;
mod server_names;
pub mod shown_feed;
mod team_grid;

pub const PATH: &str = "/logs";
pub const DAYS_PATH: &str = "/logs/days";
pub const NEWS_PATH: &str = "/logs/news";
pub const ENTRIES_PATH: &str = "/logs/entries";
pub const EXPORT_PATH: &str = "/logs/export";
pub const VIEWS_PATH: &str = "/logs/views";
pub const EXPAND_PATH: &str = "/logs/expand";
