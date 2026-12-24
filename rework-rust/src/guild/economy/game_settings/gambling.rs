//! `/economy/gambling`: which gambling games are open. A game is a command of
//! the bot, turned on or off in the rules of command access.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t};

use crate::{command_rules, enter, note};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::web::{request::JsonBody, response::Failure},
};
use guild_core::access::InGuild;

const GAMES: [&str; 4] = ["dice", "roulette", "rps", "guess"];
/// The menu showing the games: it has nothing to show once they are all
/// closed.
const MENU: &str = "games";

fn games_as_json(games: &[(&str, bool)]) -> Value {
    let games: Map<String, Value> = games
        .iter()
        .map(|(game, open)| ((*game).to_string(), json!(open)))
        .collect();
    Value::Object(games)
}

/// `GET /economy/gambling`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let rules = command_rules::of_server(db, &member.guild_id).await?;
    let games = command_rules::enabled(&rules, &GAMES);
    Ok(Json(json!({ "games": games_as_json(&games) })).into_response())
}

/// `PUT /economy/gambling`: `{ games: { dice: false, … } }`. A game that
/// isn't named keeps its state.
pub async fn save_gambling(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let sent = body
        .get("games")
        .filter(|games| games.is_object() || games.is_array());
    let Some(sent) = sent else {
        let why = t("api.gambling_games_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let mut rules = command_rules::of_server(db, &member.guild_id).await?;

    let before = command_rules::enabled(&rules, &GAMES);
    let mut games: Vec<(&str, bool)> = before
        .iter()
        .map(|(game, open)| {
            (
                *game,
                sent.get(*game).and_then(Value::as_bool).unwrap_or(*open),
            )
        })
        .collect();
    // The menu follows: closed with the last game, back with the first. In
    // between it is left alone, so that a menu closed by hand stays closed.
    let was_any_open = before.iter().any(|(_, open)| *open);
    let is_any_open = games.iter().any(|(_, open)| *open);
    let mut switched = games.clone();
    if !is_any_open {
        switched.push((MENU, false));
    } else if !was_any_open {
        switched.push((MENU, true));
    }
    command_rules::switch(&mut rules, &switched);

    command_rules::save(db, &member.guild_id, &rules).await?;

    games = command_rules::enabled(&rules, &GAMES);
    let closed: Vec<String> = games
        .iter()
        .filter(|(_, open)| !open)
        .map(|(game, _)| format!("/{game}"))
        .collect();
    let details = if closed.is_empty() {
        "Tous les jeux sont ouverts.".to_string()
    } else {
        format!("Jeux fermés : {}.", closed.join(", "))
    };
    note(db, &member, "Mise à jour jeux d'argent", &details).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "games": games_as_json(&games) })).into_response())
}
