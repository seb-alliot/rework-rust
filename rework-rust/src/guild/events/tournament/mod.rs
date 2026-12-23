//! `/api/dashboard/guilds/{guild_id}/events/{event_id}/tournament`: the board
//! of a tournament, its seeds and its scores, as the bot's
//! `tournament/tournamentService.ts`. Registering stays on Discord, with the
//! bot.
mod bracket;
pub mod public_page;
mod scores;
pub(in crate::guild) mod seeding;

use std::collections::HashMap;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};
use sea_orm::TransactionTrait;
use sea_query::OnConflict;

use self::bracket::{Entrant, Stored, Tournament};
use super::{EventInPath, kind_of};
use crate::{
    cache::{self, shared_with_bot::forget_server_at_once},
    common::{
        crypto::random_bytes, db::now, format::merged, request::JsonBody, response::Failure,
        sent_values::number,
    },
    discord::identities::{self, Identity},
    entities::{
        custom_event_registration as registration,
        event::{self, EventStatus, EventType},
        event_tournament_match as played,
    },
    guild::{access::InGuild, network::data_server},
    routes::bot_rust::live_updates::{self, tell_pages},
};

const AVATAR_SIZE: u16 = 128;

#[derive(Deserialize)]
pub struct MatchInPath {
    event_id: String,
    stage: String,
    round: String,
    position: String,
}

/// A tournament with those who signed up, the first first, and its scores.
struct Loaded {
    event: event::Model,
    registrations: Vec<registration::Model>,
    matches: Vec<played::Model>,
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// The language the bot speaks on the server: its own choice, else English.
async fn language(engine: &AEngine, guild_id: &str) -> Lang {
    let chosen = cache::server_language::chosen(engine, guild_id).await;
    let french = chosen.as_deref() == Some("fr");
    Lang::from(if french { "fr" } else { "en" })
}

/// The tournament `event_id`; refused for an event that isn't one.
async fn tournament(db: &ADb, event_id: &str) -> Result<Loaded, Failure> {
    let event = event::Entity::find_by_id(event_id)
        .one(db)
        .await?
        .filter(|event| matches!(event.kind, EventType::Tournament));
    let Some(event) = event else {
        // The bot says it in French whatever the server speaks.
        return Err(refused(&Lang::from("fr").get("bot.x6_tourn_not_found")));
    };
    let (registrations, matches) = tokio::try_join!(
        registration::Entity::find()
            .filter(registration::Column::EventId.eq(event_id))
            .order_by_asc(registration::Column::CreatedAt)
            .all(db),
        played::Entity::find()
            .filter(played::Column::EventId.eq(event_id))
            .all(db),
    )?;
    Ok(Loaded {
        event,
        registrations,
        matches,
    })
}

/// The whole board. `names` are the members as the server shows them; those
/// it doesn't know keep the name written when they signed up.
fn computed(loaded: &Loaded, names: &HashMap<String, Identity>, lang: &Lang) -> Tournament {
    let settings = bracket::settings_in(loaded.event.config.as_ref());
    let name_of = |id: &str, written: Option<&String>| -> String {
        names
            .get(id)
            .map(|identity| &identity.name)
            .filter(|name| !name.is_empty())
            .or(written.filter(|written| !written.is_empty()))
            .cloned()
            .unwrap_or_else(|| lang.get("bot.x6_tourn_player_fallback").into_owned())
    };
    let in_teams = settings.team_size > 1;
    let entrants: Vec<Entrant> = loaded
        .registrations
        .iter()
        .filter_map(|row| {
            let seed = row.seed?;
            let written = [&row.username, &row.user_tag]
                .into_iter()
                .flatten()
                .find(|written| !written.is_empty());
            let team = row
                .team_name
                .as_ref()
                .filter(|team| in_teams && !team.is_empty());
            let members = if in_teams {
                let mates = row.team_member_ids.as_deref().unwrap_or_default();
                let mut members = vec![name_of(&row.user_id, row.username.as_ref())];
                members.extend(mates.iter().map(|mate| {
                    let written = row.username.as_ref().filter(|_| *mate == row.user_id);
                    name_of(mate, written)
                }));
                members
            } else {
                Vec::new()
            };
            Some(Entrant {
                id: row.user_id.clone(),
                seed,
                name: team
                    .cloned()
                    .unwrap_or_else(|| name_of(&row.user_id, written)),
                members,
            })
        })
        .collect();
    let results: Vec<Stored> = loaded
        .matches
        .iter()
        .map(|row| Stored {
            stage: row.stage.clone(),
            round: row.round,
            position: row.position,
            player1_id: row.player1_id.clone(),
            player2_id: row.player2_id.clone(),
            score1: row.score1,
            score2: row.score2,
            sets: row.sets.clone(),
        })
        .collect();
    bracket::build(settings, entrants, &results)
}

/// The whole state of the tournament `event_id`, with the names the server
/// shows now.
async fn shown(engine: &AEngine, event_id: &str) -> Result<Value, Failure> {
    let db = &engine.db;
    let loaded = tournament(db, event_id).await?;
    let guild_id = loaded.event.guild_id.as_str();
    let lang = language(engine, guild_id).await;
    let mut ids: Vec<&str> = Vec::new();
    for row in &loaded.registrations {
        ids.push(&row.user_id);
        let mates = row.team_member_ids.as_deref().unwrap_or_default();
        ids.extend(mates.iter().map(String::as_str));
    }
    // Names that can't be read leave those written at sign-up.
    let names = identities::of_members(db, guild_id, &ids, AVATAR_SIZE)
        .await
        .unwrap_or_default();
    let board = computed(&loaded, &names, &lang);
    let event = &loaded.event;
    let state = json!({
        "event": {
            "id": event.id,
            "guildId": event.guild_id,
            "title": event.title,
            "description": event.description,
            "status": event.status.db_value(),
        },
        "registrations": loaded.registrations.len(),
        "seeded": !board.entrants.is_empty(),
    });
    Ok(merged([state, serde_json::to_value(&board)?]))
}

/// What every change answers: the bot reads the server again, the pages open
/// on it are told, then the board as it is now.
async fn changed(engine: &AEngine, member: &InGuild, event_id: &str) -> Result<Response, Failure> {
    forget_server_at_once(engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::EVENTS);
    let tournament = shown(engine, event_id).await?;
    Ok(Json(json!({ "tournament": tournament })).into_response())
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

/// `GET …/tournament`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    kind_of(&engine.db, &member, &event_id).await?;
    let tournament = shown(&engine, &event_id).await?;
    Ok(Json(json!({ "tournament": tournament })).into_response())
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
    for (seed, row) in (1..).zip(order) {
        let mut row: registration::ActiveModel = row.into();
        row.seed = Set(Some(seed));
        row.update(&transaction).await?;
    }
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
