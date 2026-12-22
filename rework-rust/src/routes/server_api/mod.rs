//! `/api/dashboard/guilds/{guild_id}/*`: what a server's dashboard reads and
//! writes, one file for each part of its menu.
mod communication;
mod community;
mod economy;
mod integrations;
mod moderation;
mod settings;
mod staff;
mod support;

use runique::prelude::*;

pub fn routes() -> Routes {
    settings::routes()
        .merge(moderation::routes())
        .merge(economy::routes())
        .merge(staff::routes())
        .merge(integrations::routes())
        .merge(communication::routes())
        .merge(community::routes())
        .merge(support::routes())
}
