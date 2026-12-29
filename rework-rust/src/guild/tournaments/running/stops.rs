//! `POST …/reopen`, `POST …/cancel` and `DELETE /tournaments/{tournament_id}`: the matches
//! that were to come won't be played as they are, and their bets are given back.
use runique::sea_orm::{Condition, QueryTrait, TransactionTrait};
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use crate::{
    TournamentInPath, bets, drafts,
    held::{CANCELLED, DRAFT, REGISTRATION, STARTED, enter, hold, not_found, read},
    loading::RUNNING,
    on_discord::{changed, planned_event, take_away},
    refused,
};
use base_database::db::now;
use base_web::response::Failure;
use entities_community_life::{
    tournament::{ActiveModel, Column, Entity, Model},
    tournament_bet as bet, tournament_entrant as entrant, tournament_match_slot as slot,
    tournament_result as result, tournament_result_change as change, tournament_vote as vote,
};
use guild_core::{access::Own, features::sections};

fn done() -> Response {
    Json(json!({ "ok": true })).into_response()
}

/// `POST …/reopen`: every result is erased and members sign up again; one that was never
/// published is a draft again.
pub async fn reopen(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member).await?;
    read(db, &data_id, &tournament_id).await?;
    let id = tournament_id.as_str();
    let transaction = db.begin().await?;
    let tournament = hold(&transaction, &data_id, id, &STARTED).await?;
    let tournament =
        tournament.ok_or_else(|| refused(StatusCode::CONFLICT, "tournament_not_running"))?;
    // The format may change before the next start: nothing that names a match is kept.
    result::Entity::delete_many()
        .filter(result::Column::TournamentId.eq(id))
        .exec(&transaction)
        .await?;
    change::Entity::delete_many()
        .filter(change::Column::TournamentId.eq(id))
        .exec(&transaction)
        .await?;
    slot::Entity::delete_many()
        .filter(slot::Column::TournamentId.eq(id))
        .exec(&transaction)
        .await?;
    entrant::Entity::update_many()
        .set(entrant::ActiveModel {
            withdrawn_at: Set(None),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(entrant::Column::TournamentId.eq(id))
        .filter(entrant::Column::WithdrawnAt.is_not_null())
        .exec(&transaction)
        .await?;
    let is_public = tournament.published_at.is_some();
    let mut row = ActiveModel {
        status: Set(if is_public { REGISTRATION } else { DRAFT }.to_string()),
        started_at: Set(None),
        finished_at: Set(None),
        draw_starts_at: Set(None),
        draw_step_ms: Set(0),
        draw_message_id: Set(None),
        updated_at: Set(now()),
        ..Default::default()
    };
    if !is_public {
        row.message_id = Set(None);
    }
    Entity::update_many()
        .set(row)
        .filter(Column::Id.eq(id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    if !is_public {
        // A draft has no message: the one that followed the votes goes.
        let channel_id = tournament.channel_id.as_deref();
        take_away(guild_id, channel_id, tournament.message_id.as_deref()).await;
    }
    stopped(&engine, guild_id, &tournament).await;
    let details = format!("« {} », résultats effacés", tournament.title);
    drafts::note(&engine, &member, "Réouverture d'un tournoi", &details).await;
    Ok(done())
}

/// What follows once `tournament`, as it was, stopped: the bets, its event and its
/// message. The bot, which drew the board of one under way, takes it off with the votes.
async fn stopped(engine: &AEngine, guild_id: &str, tournament: &Model) {
    planned_event::follow_aside(engine, guild_id, &tournament.id);
    bets::refund_all(&engine.db, guild_id, &tournament.id).await;
    changed(engine, guild_id, tournament).await;
}

/// `POST …/cancel`
pub async fn cancel(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member).await?;
    let tournament = read(db, &data_id, &tournament_id).await?;
    let cancelled = Entity::update_many()
        .set(ActiveModel {
            status: Set(CANCELLED.to_string()),
            cancelled_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(&tournament.id))
        .filter(Column::Status.is_in([DRAFT, REGISTRATION, RUNNING]))
        .exec(db)
        .await?;
    if cancelled.rows_affected == 0 {
        return Err(refused(StatusCode::CONFLICT, "tournament_not_cancellable"));
    }
    stopped(&engine, guild_id, &tournament).await;
    let details = format!("« {} »", tournament.title);
    drafts::note(&engine, &member, "Annulation d'un tournoi", &details).await;
    Ok(done())
}

/// Whether removing the tournament leaves nothing to do on Discord, nor bets to give
/// back: one opened again is a draft too.
async fn is_only_here(db: &ADb, tournament: &Model) -> Result<bool, DbErr> {
    let is_plain = tournament.status == DRAFT
        && tournament.message_id.is_none()
        && tournament.discord_event_id.is_none();
    if !is_plain {
        return Ok(false);
    }
    let id = tournament.id.as_str();
    let open_bets = bet::Entity::find()
        .select_only()
        .column(bet::Column::Id)
        .filter(bet::Column::TournamentId.eq(id))
        .filter(bet::Column::ClosedAt.is_null())
        .into_query();
    let votes = vote::Entity::find()
        .select_only()
        .column(vote::Column::Id)
        .filter(vote::Column::TournamentId.eq(id))
        .into_query();
    let has_more = Condition::any()
        .add(Expr::exists(open_bets))
        .add(Expr::exists(votes));
    let kept_by = Entity::find_by_id(id).filter(has_more).count(db).await?;
    Ok(kept_by == 0)
}

/// `DELETE /tournaments/{tournament_id}`: its entrants go with it, and its messages leave
/// Discord. Who may delete in the section removes a draft; one that members have seen
/// takes the right to manage the server.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = drafts::enter(db, &member, |rights| rights.can_delete).await?;
    let tournament = read(db, &data_id, &tournament_id).await?;
    let id = tournament.id.as_str();
    if !is_only_here(db, &tournament).await? {
        if !member.access.can_manage_settings() {
            return Err(sections::admins_only());
        }
        // Before the rows that lead to them go with the tournament.
        bets::refund_all(db, guild_id, id).await;
        let votes = search!(vote::Entity => TournamentId eq id, MessageId not_null)
            .all(db)
            .await?;
        for vote in &votes {
            take_away(guild_id, Some(&vote.channel_id), vote.message_id.as_deref()).await;
        }
        let channel_id = tournament.channel_id.as_deref();
        take_away(guild_id, channel_id, tournament.message_id.as_deref()).await;
    }
    // As it was read: published or started meanwhile, it would leave its message behind.
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(id))
        .filter(Column::Status.eq(&tournament.status))
        .exec(db)
        .await?;
    if removed.rows_affected == 0 {
        let is_there = Entity::find_by_id(id).count(db).await? > 0;
        let changed = || refused(StatusCode::CONFLICT, "tournament_changed");
        return Err(if is_there { changed() } else { not_found() });
    }
    if tournament.discord_event_id.is_some() {
        planned_event::remove_aside(guild_id, tournament.discord_event_id.clone());
    }
    let details = format!("« {} »", tournament.title);
    drafts::record_write(&engine, &member, "Suppression d'un tournoi", &details).await;
    Ok(done())
}
