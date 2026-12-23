//! `/api/dashboard/guilds/{guild_id}/*`: what a server's dashboard reads and
//! writes, one file for each part of its menu, `/api/site-admin` for its
//! website, and what is read or sent without an account.
mod communication;
mod community;
mod community_site;
mod doing_lists;
mod economy;
mod integrations;
mod moderation;
mod planning;
mod rank_card;
mod recruitment;
mod settings;
mod staff;
mod support;
mod training;
mod wellbeing;
mod without_account;
mod wrapped;

use runique::prelude::*;

pub fn routes() -> Routes {
    settings::routes()
        .merge(moderation::routes())
        .merge(economy::routes())
        .merge(staff::routes())
        .merge(planning::routes())
        .merge(doing_lists::routes())
        .merge(recruitment::routes())
        .merge(training::routes())
        .merge(wellbeing::routes())
        .merge(integrations::routes())
        .merge(communication::routes())
        .merge(community::routes())
        .merge(community_site::routes())
        .merge(support::routes())
        .merge(without_account::routes())
        .merge(wrapped::routes())
        .merge(rank_card::routes())
}
