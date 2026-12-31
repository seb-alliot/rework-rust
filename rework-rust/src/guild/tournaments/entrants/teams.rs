//! `POST …/entrants/{entrant_id}/members` and `DELETE …/members/{user_id}`: the players of
//! a team, a replacement during the tournament too.
use runique::{prelude::*, sea_orm::TransactionTrait};

use super::{
    EntrantInPath, already_in, bad_request, conflict, followed,
    held::{NOT_CANCELLED, enter, hold},
    locked, member_in, not_an_entrant, shown_name,
};
use base_database::db::{now, short_id};
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use entities_community_life::{
    tournament_team as team,
    tournament_team_member::{ActiveModel, Column, Entity},
};
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct PlayerInPath {
    tournament_id: String,
    entrant_id: String,
    user_id: String,
}

/// `POST …/members`: `{ userId }`
pub async fn add_player(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<EntrantInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let user_id = member_in(&sent);
    let user_id = user_id.ok_or_else(|| bad_request("tournament_entrant_not_member"))?;
    let name = shown_name(&member.guild_id, user_id).await?;

    let transaction = db.begin().await?;
    let id = path.tournament_id.as_str();
    let tournament = hold(&transaction, &data_id, id, &NOT_CANCELLED).await?;
    let tournament = tournament.ok_or_else(locked)?;
    let team = team::Entity::find()
        .filter(team::Column::EntrantId.eq(&path.entrant_id))
        .filter(team::Column::TournamentId.eq(id))
        .one(&transaction)
        .await?
        .ok_or_else(not_an_entrant)?;
    let players = Entity::find()
        .filter(Column::TeamId.eq(&team.id))
        .count(&transaction)
        .await?;
    if players >= u64::try_from(tournament.team_size).unwrap_or(0) {
        return Err(conflict("tournament_entrant_team_full"));
    }
    let player = ActiveModel {
        id: Set(short_id()),
        team_id: Set(team.id),
        tournament_id: Set(tournament.id.clone()),
        guild_id: Set(tournament.guild_id.clone()),
        user_id: Set(user_id.to_string()),
        name: Set(name),
        created_at: Set(now()),
    };
    player.insert(&transaction).await.map_err(already_in)?;
    transaction.commit().await?;

    let action = "Ajout d'un joueur dans une équipe";
    followed(&engine, &member, &tournament, action, user_id).await;
    Ok(done())
}

/// `DELETE …/members/{user_id}`: the team keeps its place, even empty.
pub async fn remove_player(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<PlayerInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let transaction = db.begin().await?;
    let id = path.tournament_id.as_str();
    let tournament = hold(&transaction, &data_id, id, &NOT_CANCELLED).await?;
    let tournament = tournament.ok_or_else(locked)?;
    let team = team::Entity::find()
        .filter(team::Column::EntrantId.eq(&path.entrant_id))
        .filter(team::Column::TournamentId.eq(id))
        .one(&transaction)
        .await?
        .ok_or_else(not_an_entrant)?;
    let removed = Entity::delete_many()
        .filter(Column::TeamId.eq(&team.id))
        .filter(Column::UserId.eq(&path.user_id))
        .exec(&transaction)
        .await?;
    if removed.rows_affected == 0 {
        return Err(not_an_entrant());
    }
    transaction.commit().await?;

    let action = "Retrait d'un joueur d'une équipe";
    followed(&engine, &member, &tournament, action, &path.user_id).await;
    Ok(done())
}
