//! `POST /seasons/{season_id}/rewards/retry`: gives the rewards of a season that ended and
//! that couldn't be given then.
use runique::prelude::{serde_json::json, *};

use super::{
    gifts,
    planned::{self, CoinsStatus, Planned, RoleStatus},
    write_outcomes,
};
use crate::{
    Right, enter_to_change,
    ranked_seasons::seasons::{SEASONS, SeasonInPath, tell},
};
use base_database::db::now;
use base_web::response::Failure;
use entities_progression::{leveling_season as season, leveling_season::SeasonStatus};
use guild_core::{
    access::Own,
    network::data_server_of,
    provisioning::{UnderWay, to_the_end},
};

pub async fn give_again(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SeasonInPath { season_id }): Path<SeasonInPath>,
) -> Result<Response, Failure> {
    enter_to_change(&engine.db, &member, SEASONS, Right::Configure).await?;
    let guild_id = member.guild_id;
    let (retried, remaining) =
        to_the_end(async move { give_missing(&engine, &guild_id, &season_id).await }).await?;
    let answer = json!({ "ok": true, "retried": retried, "remaining": remaining });
    Ok(Json(answer).into_response())
}

/// Gives what is still missing: how many members were seen to again, and how many still
/// miss something.
pub async fn give_missing(
    engine: &AEngine,
    guild_id: &str,
    season_id: &str,
) -> Result<(usize, usize), Failure> {
    let db = &engine.db;
    let busy = || Failure::named(StatusCode::CONFLICT, "sea_rewards_busy", &[]);
    // Held to the end: a second request would read what the first one hasn't written yet.
    let _under_way = UnderWay::start(&format!("season-rewards:{season_id}")).ok_or_else(busy)?;
    let data_id = data_server_of(db, guild_id, season::Entity).await;
    let season = search!(season::Entity => Id eq season_id, GuildId eq data_id.as_str(),
        Status eq SeasonStatus::Ended)
    .first(db)
    .await?;
    let Some(season) = season else {
        let status = StatusCode::NOT_FOUND;
        return Err(Failure::named(status, "sea_rewards_not_found", &[]));
    };
    let mut outcomes = planned::outcomes(season.granted_rewards.as_ref());
    let missing: Vec<usize> = (0..outcomes.len())
        .filter(|at| !outcomes[*at].is_complete())
        .collect();
    if missing.is_empty() {
        return Ok((0, 0));
    }
    // The bot does the same: only one of the two goes on.
    let claimed = season::Entity::update_many()
        .set(season::ActiveModel {
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(season::Column::Id.eq(season_id))
        .filter(season::Column::UpdatedAt.eq(season.updated_at))
        .exec(db)
        .await?;
    if claimed.rows_affected == 0 {
        return Err(busy());
    }

    let plan: Vec<Planned> = missing.iter().map(|at| outcomes[*at].missing()).collect();
    let given = gifts::give(engine, guild_id, &plan).await;
    for (at, again) in missing.iter().zip(given) {
        let outcome = &mut outcomes[*at];
        if outcome.role_status != Some(RoleStatus::Given) {
            outcome.role_status = again.role_status;
        }
        if outcome.coins_status != Some(CoinsStatus::Given) {
            outcome.coins_status = again.coins_status;
        }
    }
    write_outcomes(db, season_id, &outcomes).await?;
    tell(engine, guild_id).await;
    let left = outcomes.iter().filter(|outcome| !outcome.is_complete());
    Ok((missing.len(), left.count()))
}
