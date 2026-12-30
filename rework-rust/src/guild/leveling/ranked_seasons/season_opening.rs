//! `POST /seasons/{season_id}/start`: opens a season. Nothing goes back to zero: what each
//! member has is written down, and the ranking is what they earn from there.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use runique::sea_orm::{ConnectionTrait, DatabaseTransaction, QueryTrait, TransactionTrait};
use sea_query::{OnConflict, Query as Statement};

use super::{
    season_announcements,
    seasons::{SEASONS, SeasonInPath, tell},
};
use crate::{Right, enter_to_change};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_progression::{
    leveling_season as season, leveling_season::SeasonStatus, member_level as level,
    season_baseline as opening,
};
use guild_core::{access::Own, hold_server, network::data_server_of};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Opening {
    Done,
    /// One at a time: closing the other in passing would cost its rewards.
    AnotherRuns,
    /// It is gone, or opened already.
    NotUpcoming,
}

pub async fn start(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SeasonInPath { season_id }): Path<SeasonInPath>,
) -> Result<Response, Failure> {
    enter_to_change(&engine.db, &member, SEASONS, Right::Configure).await?;
    match open(&engine, &member.guild_id, &season_id).await? {
        Opening::Done => Ok(Json(json!({ "ok": true })).into_response()),
        Opening::AnotherRuns => Err(Failure::named(
            StatusCode::CONFLICT,
            "sea_another_active",
            &[],
        )),
        Opening::NotUpcoming => Err(Failure::named(
            StatusCode::NOT_FOUND,
            "sea_not_startable",
            &[],
        )),
    }
}

/// Opens the season and tells of it.
pub(super) async fn open(
    engine: &AEngine,
    guild_id: &str,
    season_id: &str,
) -> Result<Opening, Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, season::Entity).await;
    let transaction = db.begin().await?;
    // Held: two seasons opened at once would both run.
    hold_server(&transaction, &data_id).await?;
    let of_server = |status: SeasonStatus| {
        search!(season::Entity => GuildId eq data_id.as_str(), Status eq status).into_select()
    };
    let running = of_server(SeasonStatus::Active).one(&transaction).await?;
    if running.is_some() {
        return Ok(Opening::AnotherRuns);
    }
    let season = of_server(SeasonStatus::Upcoming)
        .filter(season::Column::Id.eq(season_id))
        .one(&transaction)
        .await?;
    let Some(season) = season else {
        return Ok(Opening::NotUpcoming);
    };
    // Its start becomes when the experience is read: the dates shown are those ranked.
    let opened = season::Entity::update_many()
        .set(season::ActiveModel {
            status: Set(SeasonStatus::Active),
            start_date: Set(now()),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(season::Column::Id.eq(season_id))
        .filter(season::Column::Status.eq(SeasonStatus::Upcoming))
        .exec(&transaction)
        .await?;
    if opened.rows_affected == 0 {
        return Ok(Opening::NotUpcoming);
    }
    write_down_levels(&transaction, &data_id, season_id).await?;
    transaction.commit().await?;

    tell(engine, guild_id).await;
    let event = BusinessEvent::SeasonStarted {
        season_id: season.id.clone(),
        number: season.number.into(),
        name: season.name.clone(),
        end_date: iso_date(&season.end_date),
    };
    announce(guild_id, &event);
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        season_announcements::tell_start(&engine.db, &guild_id, &season).await;
    });
    Ok(Opening::Done)
}

/// What each member has as the season opens, in one statement whatever their number.
async fn write_down_levels(
    transaction: &DatabaseTransaction,
    data_id: &str,
    season_id: &str,
) -> Result<(), DbErr> {
    let levels = level::Entity::find()
        .select_only()
        .expr_as(Expr::val(season_id), "season")
        .columns([level::Column::UserId, level::Column::Xp])
        .filter(level::Column::GuildId.eq(data_id))
        .filter(level::Column::Xp.gt(0))
        .into_query();
    let mut written = Statement::insert();
    written
        .into_table(opening::Entity)
        .columns([
            opening::Column::SeasonId,
            opening::Column::UserId,
            opening::Column::Xp,
        ])
        .on_conflict(OnConflict::new().do_nothing().to_owned());
    // Only a number of columns that doesn't match is refused.
    written
        .select_from(levels)
        .map_err(|error| DbErr::Custom(error.to_string()))?;
    transaction.execute(&written).await?;
    Ok(())
}
