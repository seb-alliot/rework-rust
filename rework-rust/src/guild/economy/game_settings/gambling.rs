//! `/economy/gambling`: which gambling games are open. A game is a command of
//! the bot, turned on or off in the rules of command access.
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t};
use std::collections::BTreeMap;

use crate::{answer_of, command_rules, enter, note};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use guild_core::access::InGuild;

const GAMES: [&str; 4] = ["dice", "roulette", "rps", "guess"];
/// The menu showing the games: it has nothing to show once they are all
/// closed.
const MENU: &str = "games";

/// Whether each game is open, by its name.
fn answer(games: Vec<(&str, bool)>) -> Response {
    let games: BTreeMap<&str, bool> = games.into_iter().collect();
    answer_of("games", games)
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
    Ok(answer(games))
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
    let mut switched: Vec<(&str, bool)> = before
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
    let is_any_open = switched.iter().any(|(_, open)| *open);
    if !is_any_open {
        switched.push((MENU, false));
    } else if !was_any_open {
        switched.push((MENU, true));
    }
    command_rules::switch(&mut rules, &switched);

    command_rules::save(db, &member.guild_id, &rules).await?;

    let games = command_rules::enabled(&rules, &GAMES);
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
    Ok(answer(games))
}
