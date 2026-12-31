//! `/api/dashboard/guilds/{guild_id}/seasons`: the seasons the members'
//! experience is ranked over.
//!
//! They are planned in `season_planning`, opened in `season_opening` and closed in
//! `season_closing`. The bot opens and closes by itself those whose date has come.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use base_bot::told::live_updates;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::{Failure, done};
use entities_progression::{leveling_season as season, leveling_season::SeasonStatus};
use guild_core::{
    access::Own,
    features::sections::{self, Sections},
    network::data_server_of,
};

/// The module, and its section.
pub(crate) const SEASONS: &str = "seasons";

#[derive(Deserialize)]
pub struct SeasonInPath {
    pub(crate) season_id: String,
}

/// Tells the bot and the open pages that a season changed.
pub(super) async fn tell(engine: &AEngine, guild_id: &str) {
    forget_server_at_once(engine, guild_id).await;
    live_updates::tell_pages(guild_id, live_updates::SEASONS);
}

/// `DELETE /seasons/{season_id}`: only a season that hasn't started yet.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SeasonInPath { season_id }): Path<SeasonInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, SEASONS).await?.rights(SEASONS);
    if !member.access.can_manage_settings() && !rights.can_delete {
        return Err(sections::admins_only());
    }
    if !erase(&engine, &member.guild_id, &season_id).await? {
        // The dashboard translates the refusal from its code.
        let why = json!({ "error": t("api.season_not_deletable"), "code": "sea_not_deletable" });
        return Err(Failure::Refused(StatusCode::NOT_FOUND, why));
    }
    Ok(done())
}

/// Erases a season that hasn't started; `false` when there is no such one.
pub async fn erase(engine: &AEngine, guild_id: &str, season_id: &str) -> Result<bool, DbErr> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, season::Entity).await;
    let removed = season::Entity::delete_many()
        .filter(season::Column::Id.eq(season_id))
        .filter(season::Column::GuildId.eq(data_id))
        .filter(season::Column::Status.eq(SeasonStatus::Upcoming))
        .exec(db)
        .await?;
    let is_erased = removed.rows_affected > 0;
    if is_erased {
        tell(engine, guild_id).await;
    }
    Ok(is_erased)
}
