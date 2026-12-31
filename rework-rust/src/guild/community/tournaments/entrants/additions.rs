//! `POST …/entrants` and `POST …/entrants/bulk`: members, names or teams enter, last by
//! their seed.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{DatabaseTransaction, TransactionTrait},
};

use super::{
    already_in, bad_request, conflict, followed,
    held::{OPEN, enter, hold},
    locked, member_in, name_in, next_seed, shown_name,
};
use crate::{
    TournamentInPath,
    board::phases::MOST_ENTRANTS,
    waiting_list::{new_place, new_team, seat_team},
};
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use entities_community_life::{
    tournament::Model, tournament_entrant as entrant, tournament_team as team,
    tournament_waiter as waiter,
};
use guild_core::access::Own;

/// `POST …/entrants`: `{ userId?, name? }`. In a tournament of teams, a name makes a team
/// and a member brings in the one that waits behind them.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let user_id = member_in(&sent);
    let name = match (name_in(sent.get("name")), user_id) {
        (Some(name), _) => name,
        (None, Some(user_id)) => shown_name(&member.guild_id, user_id).await?,
        (None, None) => return Err(bad_request("tournament_entrant_bad_name")),
    };

    let transaction = db.begin().await?;
    let tournament = hold(&transaction, &data_id, &tournament_id, &OPEN).await?;
    let tournament = tournament.ok_or_else(locked)?;
    let seed = next_seed(&transaction, &tournament).await?;
    match user_id {
        Some(user_id) if tournament.team_size > 1 => {
            seat_captain(&transaction, &tournament, user_id, seed).await?;
        }
        _ => {
            let place = new_place(&tournament, user_id, &name, seed);
            let place = place.insert(&transaction).await.map_err(already_in)?;
            if tournament.team_size > 1 {
                let team = new_team(&tournament, &place.id)?;
                team.insert(&transaction).await?;
            }
        }
    }
    if let Some(user_id) = user_id {
        waiter::Entity::delete_many()
            .filter(waiter::Column::TournamentId.eq(&tournament.id))
            .filter(waiter::Column::UserId.eq(user_id))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let details = user_id.unwrap_or(&name);
    let action = "Ajout d'un participant";
    followed(&engine, &member, &tournament, action, details).await;
    Ok(done())
}

/// Brings in the team that waits behind `user_id`.
async fn seat_captain(
    transaction: &DatabaseTransaction,
    tournament: &Model,
    user_id: &str,
    seed: i32,
) -> Result<(), Failure> {
    let waiting = waiter::Entity::find()
        .filter(waiter::Column::TournamentId.eq(&tournament.id))
        .filter(waiter::Column::UserId.eq(user_id))
        .one(transaction)
        .await?;
    let alone = || bad_request("tournament_entrant_team_only");
    let waiting = waiting.ok_or_else(alone)?;
    let team = team::Entity::find()
        .filter(team::Column::WaiterId.eq(&waiting.id))
        .one(transaction)
        .await?
        .ok_or_else(alone)?;
    seat_team(transaction, tournament, &waiting, &team.id, seed).await?;
    Ok(())
}

/// The names of `sent`, one by line, without those already taken.
fn new_names(sent: &Value, taken: Vec<String>) -> Vec<String> {
    let left = usize::try_from(MOST_ENTRANTS).unwrap_or(0);
    let left = left.saturating_sub(taken.len());
    let mut seen: HashSet<String> = taken.iter().map(|name| name.to_lowercase()).collect();
    let names = sent.get("names").and_then(Value::as_array);
    names
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .flat_map(|names| names.split('\n'))
        .filter_map(|name| name_in(Some(&json!(name))))
        .filter(|name| seen.insert(name.to_lowercase()))
        .take(left)
        .collect()
}

/// `POST …/entrants/bulk`: `{ names }`, in their order. Gives how many entered.
pub async fn add_several(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let transaction = db.begin().await?;
    let tournament = hold(&transaction, &data_id, &tournament_id, &OPEN).await?;
    let tournament = tournament.ok_or_else(locked)?;
    let taken: Vec<String> = entrant::Entity::find()
        .select_only()
        .column(entrant::Column::Name)
        .filter(entrant::Column::TournamentId.eq(&tournament.id))
        .into_tuple()
        .all(&transaction)
        .await?;
    let names = new_names(&sent, taken);
    if names.is_empty() {
        return Err(bad_request("tournament_entrant_bad_name"));
    }

    let first = next_seed(&transaction, &tournament).await?;
    let mut places = Vec::with_capacity(names.len());
    let mut teams = Vec::new();
    for (name, seed) in names.iter().zip(first..) {
        let place = new_place(&tournament, None, name, seed);
        if tournament.team_size > 1
            && let Some(id) = place.id.try_as_ref()
        {
            teams.push(new_team(&tournament, id)?);
        }
        places.push(place);
    }
    entrant::Entity::insert_many(places)
        .exec_without_returning(&transaction)
        .await?;
    if !teams.is_empty() {
        // Two codes drawn alike: nothing is added, and trying again draws others.
        team::Entity::insert_many(teams)
            .exec_without_returning(&transaction)
            .await
            .map_err(|error| match already_in(error) {
                Failure::Refused(..) => conflict("tournament_changed"),
                failure => failure,
            })?;
    }
    transaction.commit().await?;

    let details = format!("{} noms", names.len());
    let action = "Ajout de participants";
    followed(&engine, &member, &tournament, action, &details).await;
    Ok(Json(json!({ "added": names.len() })).into_response())
}
