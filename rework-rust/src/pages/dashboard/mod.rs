//! `/dashboard/{guild_id}`: a server's dashboard in Tera, next to the Svelte
//! one. The pages are grouped as in its menu; those not written yet open in the
//! Svelte one, on the same server.
pub mod communication;
pub mod community;
pub mod configuration;
pub mod economy;
pub mod general;
pub mod integrations;
// Its bar is over the member's space too.
pub(crate) mod layout;
pub mod leveling;
pub mod moderation;
pub mod old_addresses;
pub mod onboarding;
pub mod security;
// The pages outside the dashboard read its texts and name its members too.
pub(in crate::pages) mod shared;
pub mod staff;

use runique::{
    axum::{http::Uri, response::Redirect},
    prelude::*,
};

use crate::{auth::signed_in::SignedIn, common::response::Failure, user::views::Reachable};
use shared::page_links::home_of;

/// Where the member picks or adds a server.
const SERVERS: &str = "/servers";

/// `/dashboard`: the first server the member may open.
pub async fn first_server(
    Extension(engine): Extension<AEngine>,
    uri: Uri,
    member: Result<SignedIn, Response>,
) -> Result<Response, Failure> {
    let SignedIn(session) = match member {
        Ok(member) => member,
        Err(refusal) => return Ok(turned_away(refusal, &uri)),
    };
    let reachable = Reachable::ask(&engine.db, &session, false).await?;
    let guilds = reachable.open_guilds(&engine.db, &session).await?;
    let target = guilds
        .first()
        .map_or_else(|| SERVERS.to_string(), |guild| home_of(guild.id));
    Ok(Redirect::to(&target).into_response())
}

/// The gates answer the API in JSON: in a page, a visitor signs in and comes
/// back, a member without access picks another server.
pub(in crate::pages) fn turned_away(refusal: Response, uri: &Uri) -> Response {
    match refusal.status() {
        StatusCode::UNAUTHORIZED => {
            let asked = uri
                .path_and_query()
                .map_or(uri.path(), |asked| asked.as_str());
            let back = urlencoding::encode(asked);
            Redirect::to(&format!("/login?returnTo={back}")).into_response()
        }
        StatusCode::FORBIDDEN => Redirect::to(SERVERS).into_response(),
        _ => refusal,
    }
}
