//! What a browser opens outside `/api` and the pages: the public files of the dashboard,
//! and the pages the bot writes itself, which keep the security policy it gives them.
mod files;
mod from_bot;
mod link_preview;
mod outside_images;
mod robots;

pub use self::{
    files::{is_file, serve_file},
    from_bot::serve_website,
    link_preview::link_preview,
    outside_images::allow_outside_images,
    robots::robots_txt,
};
