//! `POST /giveaways`: a draw starts from the dashboard.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{
    asked::{Asked, bad_request},
    starting::start,
};
use crate::{
    Doing, enter,
    listing::{self, ListedDraw, PICTURE},
};
use base_database::whole_row::whole_row;
use base_discord_people::present_members::known_members;
use base_web::{request::JsonBody, response::Failure};
use guild_core::access::Own;

/// `POST /giveaways`
pub async fn launch(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let user_id = member.session.user_id.as_str();
    enter(db, &member, Doing::RunningDraws).await?;
    if !(sent.is_object() || sent.is_array()) {
        return Err(bad_request(&t("api.request_body_invalid")));
    }
    let draw = start(&engine, guild_id, user_id, Asked::read(&sent)?).await?;

    let known = known_members(db, guild_id, &[user_id], PICTURE).await?;
    let shown = ListedDraw {
        row: whole_row(&draw),
        creator_profile: Some(listing::profile(user_id, &known)),
        winner_profiles: Vec::new(),
        pending_winner_profiles: Vec::new(),
    };
    Ok(Json(json!({ "giveaway": shown })).into_response())
}
