//! Drawing the seeds, swapping them, and the scores.
use std::collections::HashMap;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
};
use sea_orm::TransactionTrait;

use super::{
    bracket, changed,
    computed_board::{computed, tournament},
    language, refused, scores,
};
use crate::{EventInPath, kind_of};
use base_database::{db::now, places::numbered};
use base_security::crypto::random_bytes;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::number;
use entities_community_life::{
    custom_event_registration as registration,
    event::{self, EventStatus},
    event_tournament_match as played,
};
use guild_core::{access::InGuild, network::data_server};
use sea_query::OnConflict;

#[derive(Deserialize)]
pub struct MatchInPath {
    event_id: String,
    pub(super) stage: String,
    pub(super) round: String,
    pub(super) position: String,
}

/// `W`, `L`, `GF`, `P3`, `PO` or `G` and one or two digits.
fn is_stage(stage: &str) -> bool {
    let group = stage.strip_prefix('G').is_some_and(|group| {
        (1..=2).contains(&group.len()) && group.bytes().all(|digit| digit.is_ascii_digit())
    });
    group || ["W", "L", "GF", "P3", "PO"].contains(&stage)
}

/// The round (from 1) and the position (from 0) an address names, once its
/// stage is one a board can hold.
fn match_key(path: &MatchInPath, lang: &Lang) -> Result<(i32, i32), Failure> {
    let whole = |text: &String, lowest: f64| {
        number(Some(&Value::String(text.clone())))
            .filter(|sent| sent.fract() == 0.0 && *sent >= lowest && *sent <= f64::from(i32::MAX))
            .map(|sent| sent as i32)
    };
    match (whole(&path.round, 1.0), whole(&path.position, 0.0)) {
        (Some(round), Some(position)) if is_stage(&path.stage) => Ok((round, position)),
        _ => Err(refused(&lang.get("bot.x6_tourn_match_not_found"))),
    }
}

/// The same list in a drawn order.
fn shuffled<T>(mut list: Vec<T>) -> Vec<T> {
    for last in (1..list.len()).rev() {
        let Some(drawn) = random_bytes::<8>() else {
            break;
        };
        let other = usize::try_from(u64::from_le_bytes(drawn) % (last as u64 + 1)).unwrap_or(0);
        list.swap(last, other);
    }
    list
}

/// `POST …/tournament/generate`: `{ shuffle? }`. Sets the seeds and starts
/// the tournament; the scores of a former board are erased.
pub async fn generate(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    kind_of(db, &member, &event_id).await?;
    let loaded = tournament(db, &event_id).await?;
    let shuffle = sent.get("shuffle").and_then(Value::as_bool) == Some(true);

    if loaded.registrations.len() < 2 {
        let lang = language(&engine, &loaded.event.guild_id).await;
        return Err(refused(&lang.get("bot.x6_tourn_need_two")));
    }
    let order = if shuffle {
        shuffled(loaded.registrations)
    } else {
        loaded.registrations
    };

    let transaction = db.begin().await?;
    played::Entity::delete_many()
        .filter(played::Column::EventId.eq(event_id.as_str()))
        .exec(&transaction)
        .await?;
    let seeds: Vec<(&str, i32)> = order.iter().map(|row| row.id.as_str()).zip(1..).collect();
    numbered::<registration::Entity>(
        registration::Column::Id,
        registration::Column::Seed,
        None,
        &seeds,
    )
    .exec(&transaction)
    .await?;
    let mut event: event::ActiveModel = loaded.event.into();
    event.status = Set(EventStatus::Ongoing);
    event.update(&transaction).await?;
    transaction.commit().await?;

    changed(&engine, &member, &event_id).await
}

/// `POST …/tournament/reset`: back to sign-ups, seeds and scores erased.
pub async fn reset(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
    JsonBody(_): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    kind_of(db, &member, &event_id).await?;
    let loaded = tournament(db, &event_id).await?;

    let transaction = db.begin().await?;
    played::Entity::delete_many()
        .filter(played::Column::EventId.eq(event_id.as_str()))
        .exec(&transaction)
        .await?;
    // Whoever signed up or left since the tournament was read included.
    registration::Entity::update_many()
        .set(registration::ActiveModel {
            seed: Set(None),
            ..Default::default()
        })
        .filter(registration::Column::EventId.eq(event_id.as_str()))
        .exec(&transaction)
        .await?;
    let mut event: event::ActiveModel = loaded.event.into();
    event.status = Set(EventStatus::Published);
    event.update(&transaction).await?;
    transaction.commit().await?;

    changed(&engine, &member, &event_id).await
}

/// `POST …/tournament/swap`: `{ seedA, seedB }`, two seeds trading places
/// before the start.
pub async fn swap(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    kind_of(db, &member, &event_id).await?;
    let mut loaded = tournament(db, &event_id).await?;
    let lang = language(&engine, &loaded.event.guild_id).await;
    // Taken out of the list: the same seed asked twice finds nobody the
    // second time.
    let mut seeded = |name: &str| {
        let seed = number(sent.get(name))?;
        let at = loaded
            .registrations
            .iter()
            .position(|row| row.seed.is_some_and(|held| f64::from(held) == seed))?;
        Some(loaded.registrations.swap_remove(at))
    };

    let (Some(first), Some(second)) = (seeded("seedA"), seeded("seedB")) else {
        return Err(refused(&lang.get("bot.x6_tourn_seeds_not_found")));
    };

    let (first_seed, second_seed) = (first.seed, second.seed);
    let transaction = db.begin().await?;
    let mut first: registration::ActiveModel = first.into();
    first.seed = Set(second_seed);
    first.update(&transaction).await?;
    let mut second: registration::ActiveModel = second.into();
    second.seed = Set(first_seed);
    second.update(&transaction).await?;
    transaction.commit().await?;

    changed(&engine, &member, &event_id).await
}

/// `PUT …/tournament/matches/{stage}/{round}/{position}`: `{ score1, score2 }`
/// or `{ sets }`, the score of a match.
pub async fn report(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(path): Path<MatchInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let event_id = path.event_id.as_str();
    kind_of(db, &member, event_id).await?;
    let loaded = tournament(db, event_id).await?;
    let lang = language(&engine, &loaded.event.guild_id).await;
    let (round, position) = match_key(&path, &lang)?;

    let board = computed(&loaded, &HashMap::new(), &lang);
    let place = usize::try_from(round)
        .ok()
        .zip(usize::try_from(position).ok());
    let found = place
        .and_then(|(round, position)| bracket::find_match(&board, &path.stage, round, position));
    let Some(found) = found else {
        return Err(refused(&lang.get("bot.x6_tourn_match_not_found")));
    };
    let score = scores::checked(found, &sent, board.settings.set_detail, &lang)
        .map_err(|why| refused(&why))?;
    // A match that can be scored has its two players.
    let (Some(one), Some(two)) = (&found.player1, &found.player2) else {
        return Err(refused(&lang.get("bot.x6_bracket_match_not_playable")));
    };
    // Without the detail of the sets, the bot writes a JSON `null`.
    let sets = Some(score.sets.map_or(Value::Null, |sets| json!(sets)));

    // One statement, as the bot's upsert: two scores sent together for the
    // same match don't collide on its unique place.
    // Bot: tournamentService.ts, `prisma.eventTournamentMatch.upsert`.
    let place = [
        played::Column::EventId,
        played::Column::Stage,
        played::Column::Round,
        played::Column::Position,
    ];
    let scored = [
        played::Column::Player1Id,
        played::Column::Player2Id,
        played::Column::Score1,
        played::Column::Score2,
        played::Column::Sets,
        played::Column::UpdatedAt,
    ];
    played::Entity::insert(played::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        event_id: Set(event_id.to_string()),
        stage: Set(path.stage.clone()),
        round: Set(round),
        position: Set(position),
        player1_id: Set(one.id.clone()),
        player2_id: Set(two.id.clone()),
        score1: Set(score.score1),
        score2: Set(score.score2),
        sets: Set(sets),
        updated_at: Set(now()),
    })
    .on_conflict(OnConflict::columns(place).update_columns(scored).to_owned())
    .exec_without_returning(db)
    .await?;

    changed(&engine, &member, event_id).await
}

/// `DELETE …/tournament/matches/{stage}/{round}/{position}`: erases the score
/// of a match.
pub async fn clear(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(path): Path<MatchInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let event_id = path.event_id.as_str();
    kind_of(db, &member, event_id).await?;
    // The event's server is the one whose data the member's server uses.
    let data_id = data_server(db, &member.guild_id).await;
    let lang = language(&engine, &data_id).await;
    let (round, position) = match_key(&path, &lang)?;

    played::Entity::delete_many()
        .filter(played::Column::EventId.eq(event_id))
        .filter(played::Column::Stage.eq(path.stage.as_str()))
        .filter(played::Column::Round.eq(round))
        .filter(played::Column::Position.eq(position))
        .exec(db)
        .await?;

    changed(&engine, &member, event_id).await
}
