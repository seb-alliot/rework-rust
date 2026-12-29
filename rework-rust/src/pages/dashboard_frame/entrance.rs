//! `/dashboard`, and where goes who may not open a page.
use runique::{
    axum::{http::Uri, response::Redirect},
    prelude::*,
};

use base_auth::signed_in::SignedIn;
use base_web::response::Failure;
use guild_core::user::views::Reachable;
use tools::page::page_links::home_of;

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
pub fn turned_away(refusal: Response, uri: &Uri) -> Response {
    match refusal.status() {
        StatusCode::UNAUTHORIZED => {
            let asked = uri
                .path_and_query()
                .map_or(uri.path(), |asked| asked.as_str());
            let back = runique::urlencoding::encode(asked);
            Redirect::to(&format!("/login?returnTo={back}")).into_response()
        }
        StatusCode::FORBIDDEN => Redirect::to(SERVERS).into_response(),
        _ => refusal,
    }
}
