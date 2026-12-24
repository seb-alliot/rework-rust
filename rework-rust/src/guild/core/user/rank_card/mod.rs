//! `/api/user/rank-card`: the card `/rank` draws for a member, the same on
//! every server. What they picked for it, among what their achievements open.
//!
//! The bot draws the card, and its preview with it. It reads the choices and
//! the achievements from the same Redis keys, kept a minute.
mod achievements;
mod choices;
mod level_curve;
mod measures;

use runique::prelude::serde_json::json;
use runique::prelude::*;

use base::{
    auth::signed_in::SignedIn,
    cache::rank_cards,
    common::web::{request::JsonBody, response::Failure},
};
pub use formulaires::user::rank_card_catalogue as catalogue;

/// Makes the bot and this server read a member's card again.
pub async fn forget(engine: &AEngine, user_id: &str) {
    let keys = [
        achievements::state_key(user_id),
        achievements::drawable_key(user_id),
        choices::choices_key(user_id),
    ];
    for key in keys {
        rank_cards::forget(engine, &key).await;
    }
}

/// `GET /api/user/rank-card`. The achievements first: those just reached are
/// written down, and reading the choices must see them not to take them away.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let user_id = session.user_id.as_str();
    let achievements = achievements::achievements_of_member(&engine, user_id).await?;
    let customization = choices::read(&engine, user_id).await?;
    let answer = json!({ "customization": customization, "achievements": achievements });
    Ok(Json(answer).into_response())
}

/// `PUT /api/user/rank-card`: what isn't sent keeps its value.
pub async fn save_rank_card(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let user_id = session.user_id.as_str();
    let achievements = achievements::achievements_of_member(&engine, user_id).await?;
    let earned = achievements::earned_in(&achievements);
    let customization = choices::save(&engine, user_id, &body, &earned).await?;
    Ok(Json(json!({ "customization": customization })).into_response())
}
