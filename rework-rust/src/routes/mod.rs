//! The application's routes: each one named, so templates link to it with
//! `{% link "name" %}` instead of writing the path.
//!
//! A route rewritten in Rust is declared by its own path: it wins over
//! `/api/{*path}`, which hands the others to the TypeScript bot. Both write to
//! the same database. The dashboard and the bot's pages come after them all
//! (`left_to_bot`).
//!
//! One file for each theme, each with its own `urlpatterns!`: the macro goes
//! one level deeper for each route, and Rust allows 128 levels. A file that
//! nears a hundred routes is split.
mod administration;
pub mod bot_rust;
mod dashboard;
mod health;
mod notifications_and_updates;
mod old_dashboard_addresses;
mod public;
mod security_pages;
mod server_api;
mod sign_in;

use runique::prelude::*;

pub fn routes() -> Routes {
    health::routes()
        .merge(public::routes())
        .merge(sign_in::routes())
        .merge(administration::routes())
        .merge(server_api::routes())
        .merge(notifications_and_updates::routes())
        .merge(dashboard::routes())
        .merge(dashboard::administration::routes())
        .merge(dashboard::analytics::routes())
        .merge(dashboard::communication::routes())
        .merge(dashboard::community::routes())
        .merge(dashboard::community_site::routes())
        .merge(dashboard::configuration::routes())
        .merge(dashboard::economy::routes())
        .merge(dashboard::general::routes())
        .merge(dashboard::integrations::routes())
        .merge(dashboard::leveling::routes())
        .merge(dashboard::moderation::routes())
        .merge(dashboard::onboarding::routes())
        .merge(dashboard::planning::routes())
        .merge(dashboard::public_server_pages::routes())
        .merge(dashboard::rpg::routes())
        .merge(dashboard::staff::routes())
        .merge(dashboard::staff_management::routes())
        .merge(dashboard::tickets::routes())
        .merge(dashboard::wellbeing::routes())
        .merge(dashboard::without_menu::routes())
        .merge(security_pages::routes())
        .merge(old_dashboard_addresses::routes())
        .merge(bot_rust::left_to_bot::routes())
}
