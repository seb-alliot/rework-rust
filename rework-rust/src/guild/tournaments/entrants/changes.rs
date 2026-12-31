//! A place renamed, handed to someone else, given up or taken back, and the order of the
//! seeds.
use runique::{
    prelude::{serde_json::Value, *},
    sea_orm::TransactionTrait,
};

use super::{
    EntrantInPath, already_in, bad_request, conflict, followed,
    held::{NOT_CANCELLED, OPEN, STARTED, enter, hold},
    loading::load,
    locked, member_in, name_in, not_an_entrant, note, on_discord, seeds_locked, shown_name,
};
use crate::{TournamentInPath, results::settle, waiting_list};
use base_database::{db::now, places::numbered};
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use base_writing::format::strings_in;
use entities_community_life::{
    tournament_entrant::{ActiveModel, Column, Entity},
    tournament_waiter as waiter,
};
use guild_core::access::Own;

/// `PATCH …/entrants/{entrant_id}`: `{ userId?, name? }`. The place keeps its results,
/// and who takes it over cancels the forfeit of the one before.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<EntrantInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let user_id = member_in(&sent);
    let mut row = ActiveModel {
        updated_at: Set(now()),
        ..Default::default()
    };
    if let Some(name) = sent.get("name") {
        let name = name_in(Some(name));
        let name = name.ok_or_else(|| bad_request("tournament_entrant_bad_name"))?;
        row.name = Set(name);
    }
    if let Some(user_id) = user_id {
        if !row.name.is_set() {
            row.name = Set(shown_name(&member.guild_id, user_id).await?);
        }
        row.user_id = Set(Some(user_id.to_string()));
        row.withdrawn_at = Set(None);
    } else if matches!(sent.get("userId"), Some(Value::Null)) || sent["userId"] == "" {
        row.user_id = Set(None);
    }

    let transaction = db.begin().await?;
    let id = path.tournament_id.as_str();
    let tournament = hold(&transaction, &data_id, id, &NOT_CANCELLED).await?;
    let tournament = tournament.ok_or_else(locked)?;
    if user_id.is_some() && tournament.team_size > 1 {
        return Err(bad_request("tournament_entrant_team_only"));
    }
    let changed = Entity::update_many()
        .set(row)
        .filter(Column::Id.eq(&path.entrant_id))
        .filter(Column::TournamentId.eq(id))
        .exec(&transaction)
        .await
        .map_err(already_in)?;
    if changed.rows_affected == 0 {
        return Err(not_an_entrant());
    }
    if let Some(user_id) = user_id {
        waiter::Entity::delete_many()
            .filter(waiter::Column::TournamentId.eq(id))
            .filter(waiter::Column::UserId.eq(user_id))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let action = "Modification d'un participant";
    followed(&engine, &member, &tournament, action, &path.entrant_id).await;
    Ok(done())
}

/// `DELETE …/entrants/{entrant_id}`, before the start alone. The first who waits gets
/// the place.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<EntrantInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let transaction = db.begin().await?;
    let id = path.tournament_id.as_str();
    let tournament = hold(&transaction, &data_id, id, &OPEN).await?;
    let tournament = tournament.ok_or_else(locked)?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(&path.entrant_id))
        .filter(Column::TournamentId.eq(id))
        .exec(&transaction)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_an_entrant());
    }
    let seated = waiting_list::fill(&transaction, &tournament).await?;
    transaction.commit().await?;

    waiting_list::tell_seated(db, &member.guild_id, &tournament, seated);
    let action = "Retrait d'un participant";
    followed(&engine, &member, &tournament, action, &path.entrant_id).await;
    Ok(done())
}

/// `PUT …/entrants/{entrant_id}/withdrawn`: `{ withdrawn }`. The matches left to play go
/// to the opponents, which may end the tournament; those played stay.
pub async fn withdraw(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<EntrantInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let gives_up = sent.get("withdrawn") == Some(&Value::Bool(true));
    let transaction = db.begin().await?;
    let id = path.tournament_id.as_str();
    if hold(&transaction, &data_id, id, &STARTED).await?.is_none() {
        return Err(conflict("tournament_entrant_not_started"));
    }
    let changed = Entity::update_many()
        .set(ActiveModel {
            withdrawn_at: Set(gives_up.then(now)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(&path.entrant_id))
        .filter(Column::TournamentId.eq(id))
        .exec(&transaction)
        .await?;
    if changed.rows_affected == 0 {
        return Err(not_an_entrant());
    }
    transaction.commit().await?;

    settle(&engine, &member.guild_id, &data_id, id).await?;
    let action = if gives_up {
        "Forfait d'un participant"
    } else {
        "Forfait annulé"
    };
    note(&engine, &member, action, &path.entrant_id).await;
    Ok(done())
}

/// `PUT …/entrants/order`: `{ entrantIds }`, before the start. Those left out come after,
/// in the order they had.
pub async fn order(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let ranks: HashMap<&str, usize> = sent
        .get("entrantIds")
        .into_iter()
        .flat_map(strings_in)
        .enumerate()
        .map(|(rank, id)| (id, rank))
        .collect();

    let transaction = db.begin().await?;
    let tournament = hold(&transaction, &data_id, &tournament_id, &OPEN).await?;
    let tournament = tournament.ok_or_else(seeds_locked)?;
    let mut loaded = load(&transaction, &[&tournament]).await?;
    let loaded = loaded.remove(&tournament.id);
    let mut entrants = loaded.map(|loaded| loaded.entrants).unwrap_or_default();
    // Stable: those left out keep their order.
    entrants.sort_by_key(|entrant| {
        ranks
            .get(entrant.id.as_str())
            .copied()
            .unwrap_or(usize::MAX)
    });
    let seeds: Vec<(&str, i32)> = entrants
        .iter()
        .map(|entrant| entrant.id.as_str())
        .zip(1..)
        .collect();
    if !seeds.is_empty() {
        numbered::<Entity>(Column::Id, Column::Seed, Some(Column::UpdatedAt), &seeds)
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    on_discord::changed(&engine, &member.guild_id, &tournament).await;
    Ok(done())
}
