//! The pages written with Tera, in `templates/`: one file for each theme,
//! all brought together in `routes/mod.rs`.
pub(super) mod administration;
pub(super) mod analytics;
pub(super) mod communication;
pub(super) mod community;
pub(super) mod community_site;
pub(super) mod configuration;
pub(super) mod economy;
pub(super) mod general;
pub(super) mod integrations;
pub(super) mod leveling;
pub(super) mod moderation;
pub(super) mod onboarding;
pub(super) mod planning;
pub(super) mod public_server_pages;
pub(super) mod rpg;
pub(super) mod staff;
pub(super) mod staff_management;
pub(super) mod tickets;
pub(super) mod wellbeing;
pub(super) mod without_menu;

use crate::pages::{components, dashboard, forms_demo, not_found::instead_of_nothing};
use runique::{
    axum::{handler::Handler, middleware::from_fn, routing::MethodRouter},
    prelude::*,
};

/// The route of a page: what it doesn't find is said by `pages/not_found.html`.
pub(super) fn page<H, T>(handler: H) -> MethodRouter
where
    H: Handler<T, ()>,
    T: 'static,
{
    get(handler).layer(from_fn(instead_of_nothing))
}

/// What belongs to no theme: the way in, what the layout asks for by itself,
/// and the pages that show the components.
pub fn routes() -> Routes {
    urlpatterns! {
        "/dashboard" => page(dashboard::first_server), name = "first_server",
        "/dashboard/{guild_id}/palette" => page(dashboard::layout::command_palette::of_server), name = "server_command_palette",
        "/dev/components" => page(components::components_page), name = "components",
        "/dev/formulaires" => page(forms_demo::forms_page), name = "forms_demo",
        "/dashboard/bot-state" => get(dashboard::layout::bot_state::bot_state), name = "bot_state",
    }
}
