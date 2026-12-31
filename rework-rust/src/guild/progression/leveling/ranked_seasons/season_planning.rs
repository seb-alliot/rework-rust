//! `POST /seasons` and `PATCH /seasons/{season_id}`: plans a season, or changes one that
//! isn't over. One whose start is already past opens at once.

use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::TransactionTrait,
};

use super::{
    season_input::SeasonInput,
    season_opening::{self, Opening},
    seasons::{SEASONS, SeasonInPath, tell},
};
use crate::{Right, enter_to_change};
use base_database::{db::now, whole_row::whole_row};
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use entities_progression::{leveling_season as season, leveling_season::SeasonStatus};
use guild_core::{access::Own, hold_server, network::data_server_of};

/// `POST`: answers with the season.
pub async fn plan(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter_to_change(&engine.db, &member, SEASONS, Right::Configure).await?;
    let season = create_sent(&engine, &member.guild_id, &sent).await?;
    Ok((StatusCode::CREATED, Json(whole_row(&season))).into_response())
}

/// Plans the season `sent` describes, under the names of the dashboard.
pub async fn create_sent(
    engine: &AEngine,
    guild_id: &str,
    sent: &Value,
) -> Result<season::Model, Failure> {
    create(engine, guild_id, &SeasonInput::read(sent)?).await
}

/// Writes the season after the last one, and opens it when its time has come and no other
/// one runs.
pub(super) async fn create(
    engine: &AEngine,
    guild_id: &str,
    input: &SeasonInput,
) -> Result<season::Model, Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, season::Entity).await;
    let transaction = db.begin().await?;
    // Held: two seasons planned at once would take the same number.
    hold_server(&transaction, &data_id).await?;
    let last: Option<i32> = search!(season::Entity => GuildId eq data_id.as_str(), desc Number)
        .into_select()
        .select_only()
        .column(season::Column::Number)
        .into_tuple()
        .one(&transaction)
        .await?;
    let planned = season::ActiveModel {
        guild_id: Set(data_id),
        number: Set(last.unwrap_or(0) + 1),
        start_date: Set(input.start),
        ..input.columns()
    };
    let planned = planned.insert(&transaction).await?;
    transaction.commit().await?;

    if input.start <= now()
        && season_opening::open(engine, guild_id, &planned.id).await? == Opening::Done
    {
        // Opening it changed its status and its start.
        let opened = search!(season::Entity => Id eq planned.id.as_str());
        return Ok(opened.first(db).await?.unwrap_or(planned));
    }
    tell(engine, guild_id).await;
    Ok(planned)
}

/// `PATCH`: what isn't sent stays.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SeasonInPath { season_id }): Path<SeasonInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter_to_change(&engine.db, &member, SEASONS, Right::Configure).await?;
    write_changes(&engine, &member.guild_id, &season_id, &sent).await?;
    Ok(done())
}

/// Changes a season that isn't over: what isn't `sent` stays.
pub async fn write_changes(
    engine: &AEngine,
    guild_id: &str,
    season_id: &str,
    sent: &Value,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server_of(db, guild_id, season::Entity).await;
    let season = search!(season::Entity =>
        Id eq season_id, GuildId eq data_id.as_str())
    .first(db)
    .await?;
    let gone = || Failure::named(StatusCode::NOT_FOUND, "sea_not_editable", &[]);
    let season = season.filter(|season| season.status != SeasonStatus::Ended);
    let season = season.ok_or_else(gone)?;
    let input = SeasonInput::changed(&season, sent)?;

    let is_upcoming = season.status == SeasonStatus::Upcoming;
    let mut changes = input.columns();
    changes.updated_at = Set(now());
    if input.end != season.end_date {
        // The members are told again before the new end.
        changes.reminder_sent_at = Set(None);
    }
    if is_upcoming {
        changes.start_date = Set(input.start);
    }
    // One that opened or ended meanwhile is left as it is.
    let written = season::Entity::update_many()
        .set(changes)
        .filter(season::Column::Id.eq(season.id.as_str()))
        .filter(season::Column::Status.eq(season.status.clone()))
        .exec(db)
        .await?;
    if written.rows_affected == 0 {
        return Err(gone());
    }
    if is_upcoming && input.start <= now() {
        season_opening::open(engine, guild_id, &season.id).await?;
    }
    tell(engine, guild_id).await;
    Ok(())
}
