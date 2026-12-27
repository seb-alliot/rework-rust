//! What a browser opens outside `/api` and the pages: the public files of the dashboard,
//! and the pages the bot writes itself, which keep the security policy it gives them.
mod files;
mod from_bot;
mod outside_images;
mod robots;

pub use self::{
    files::{is_file, serve_file},
    from_bot::{link_preview, serve_website},
    outside_images::allow_outside_images,
    robots::robots_txt,
};
