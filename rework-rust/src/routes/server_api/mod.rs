//! `/api/dashboard/guilds/{guild_id}/*`: what a server's dashboard reads and
//! writes, one file for each part of its menu, `/api/site-admin` for its
//! website, and what is read or sent without an account.
mod communication;
mod community;
mod community_site;
mod economy;
mod integrations;
mod moderation;
mod rank_card;
mod settings;
mod staff;
mod support;
mod without_account;
mod wrapped;

use runique::prelude::*;

pub fn routes() -> Routes {
    settings::routes()
        .merge(moderation::routes())
        .merge(economy::routes())
        .merge(staff::routes())
        .merge(integrations::routes())
        .merge(communication::routes())
        .merge(community::routes())
        .merge(community_site::routes())
        .merge(support::routes())
        .merge(without_account::routes())
        .merge(wrapped::routes())
        .merge(rank_card::routes())
}
