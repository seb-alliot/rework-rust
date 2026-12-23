//! `/api/shop-admin/{guild_id}`: the shop of a server, paid in the bot's
//! currency. Its settings, its offers and its promo codes.
//!
//! Deciding on an order delivers it on Discord: the bot keeps it.
//!
//! The page reads the refusals by their code, not by a sentence.
pub mod offer_changes;
pub mod offers;
pub mod overview;
pub mod promo_codes;
pub mod settings;

use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    common::response::Failure,
    guild::{access::InGuild, features::sections::Sections, network::data_server},
};

/// The section whose right to configure opens the shop's settings.
const ECONOMY: &str = "economy";
/// The offers, and the promo codes, a server has at most.
const MOST_OFFERS: usize = 100;
const MOST_CODES: u64 = 100;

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
    Ok(data_server(db, &member.guild_id).await)
}
