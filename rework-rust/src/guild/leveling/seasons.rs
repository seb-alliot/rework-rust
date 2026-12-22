//! `/api/dashboard/guilds/{guild_id}/seasons`: the seasons the members'
//! experience is ranked over.
//!
//! Planning, opening and closing a season stay with the bot: it reads every
//! member's experience and hands out Discord roles.
use runique::{prelude::*, translation::t};
use serde_json::json;

use crate::{
    bot::live_updates,
    common::response::Failure,
    entities::leveling_season::{self as season, SeasonStatus},
    guild::{access::InGuild, features::sections::Sections, network::data_server},
};

/// The module, and its section.
const SEASONS: &str = "seasons";

#[derive(Deserialize)]
pub struct SeasonInPath {
    season_id: String,
}

/// `DELETE /seasons/{season_id}`: only a season that hasn't started yet.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(SeasonInPath { season_id }): Path<SeasonInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, SEASONS).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let removed = season::Entity::delete_many()
        .filter(season::Column::Id.eq(season_id))
        .filter(season::Column::GuildId.eq(data_id))
        .filter(season::Column::Status.eq(SeasonStatus::Upcoming))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        // The dashboard translates the refusal from its code.
        let why = json!({ "error": t("api.season_not_deletable"), "code": "sea_not_deletable" });
        return Err(Failure::Refused(StatusCode::NOT_FOUND, why));
    }
    live_updates::tell_pages(&member.guild_id, live_updates::SEASONS);
    Ok(Json(json!({ "ok": true })).into_response())
}
