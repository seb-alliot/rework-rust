//! `/api/shop-admin/{guild_id}`: the shop of a server, paid in the bot's
//! currency. Its settings, its offers, its promo codes and its orders.
//!
//! The page reads the refusals by their code, not by a sentence.
pub mod offer_changes;
pub mod offers;
pub mod orders;
pub mod overview;
pub mod promo_codes;
pub mod public_shop;
pub mod purchase;
pub mod renewals;
pub mod settings;

use runique::prelude::serde_json::json;
use runique::prelude::*;

use crate::formulaires::MOST_OFFERS;
use base_web::response::Failure;
use entities_games::shop_settings;
use guild_core::{access::InGuild, features::sections::Sections, network::data_server_of};

/// The section whose right to configure opens the shop's settings.
const ECONOMY: &str = "economy";
/// The promo codes a server has at most.
const MOST_CODES: u64 = 100;

/// Whether the shop sells: one nobody has set up yet does.
pub fn is_open(settings: Option<&shop_settings::Model>) -> bool {
    settings.is_none_or(|settings| settings.enabled)
}

fn refused(status: StatusCode, code: &str) -> Failure {
    Failure::Refused(status, json!({ "error": code, "detail": null }))
}

/// Refuses whoever neither manages the server nor configures its economy.
/// Gives the server whose data this one uses.
async fn enter(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    if !member.access.can_manage_settings() {
        let rights = Sections::of_any_module(db, member).await?.rights(ECONOMY);
        if !rights.can_configure {
            return Err(Failure::Refused(
                StatusCode::FORBIDDEN,
                json!({ "error": "forbidden" }),
            ));
        }
    }
    Ok(data_server_of(db, &member.guild_id, shop_settings::Entity).await)
}
