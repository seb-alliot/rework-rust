//! `POST /tournaments` and `DELETE /tournaments/{tournament_id}`: a tournament
//! nobody sees yet, created and removed. One that has something on Discord (its
//! message, an event, votes, bets to pay back) is removed by the bot.
use chrono::NaiveDateTime;
use runique::axum::{body::Body, http};
use runique::prelude::serde_json::{Value, json};
use runique::{
    http::request::Request as Page,
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::{Condition, DatabaseTransaction, QueryTrait, TransactionTrait};

use super::{
    TOURNAMENTS, TournamentInPath,
    board::phases::{self, Phase, Rules},
};
use crate::formulaires::TournamentDetails;
use base_bot::{
    relay::forward_to_bot,
    told::live_updates::{self, tell_pages},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::short_id;
use base_discord::server_content::channels;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::strings_in,
    sent_values::{date_in, number, text},
};
use entities_community_life::{
    tournament::{ActiveModel, Column, Entity},
    tournament_bet as bet, tournament_vote as vote,
};
use form_shared::sent_columns::checked;
use guild_core::{
    access::{InGuild, Own},
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
    journal,
    network::data_server,
};

const DRAFT: &str = "DRAFT";
/// A message holds a button for each choice: four rows of five.
const MOST_VOTE_CHOICES: i64 = 20;

fn refused(status: StatusCode, code: &str, why: &str) -> Failure {
    Failure::Refused(status, json!({ "error": why, "code": code }))
}

fn bad_request(code: &str, why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, code, why)
}

/// Refuses a server where the module is off, and who may neither manage the
/// server nor do what `may` asks of the section. Gives the server whose data
/// this one uses.
async fn enter(db: &ADb, member: &InGuild, may: fn(Rights) -> bool) -> Result<String, Failure> {
    let sections = Sections::of(db, member, TOURNAMENTS).await?;
    if !member.access.can_manage_settings() && !may(sections.rights(TOURNAMENTS)) {
        return Err(sections::admins_only());
    }
    Ok(data_server(db, &member.guild_id).await)
}

/// What the page sends of a tournament, but its channel and its phases. A
/// number that is wrong becomes the usual one, a date that is wrong none.
fn details(sent: &Value) -> Result<ActiveModel, Failure> {
    let title = text(sent.get("title"));
    let description = text(sent.get("description"));
    let refusal = TournamentDetails::title_refusal(title)
        .or_else(|| TournamentDetails::description_refusal(description));
    if let Some(why) = refusal {
        return Err(bad_request("tournament_bad_details", &t(why)));
    }
    let start = sent.get("scheduledAt").and_then(Value::as_str);
    let count = |name: &str| number(sent.get(name));
    let roles = |name: &str| {
        let sent = sent.get(name).into_iter().flat_map(strings_in);
        TournamentDetails::roles_among(sent)
    };
    Ok(ActiveModel {
        title: Set(title.to_string()),
        description: Set(description.to_string()),
        max_entrants: Set(TournamentDetails::places_in(count("maxEntrants"))),
        required_role_ids: Set(Some(roles("requiredRoleIds"))),
        result_role_ids: Set(Some(roles("resultRoleIds"))),
        scheduled_at: Set(start.and_then(date_in)),
        vote_minutes: Set(TournamentDetails::vote_minutes_in(count("voteMinutes"))),
        votes_at_once: Set(TournamentDetails::votes_at_once_in(count("votesAtOnce"))),
        team_size: Set(TournamentDetails::team_size_in(count("teamSize"))),
        ..Default::default()
    })
}

/// Whether a lobby has more players than a vote has buttons.
fn is_too_big_to_vote(phase: &Phase) -> bool {
    match phase.rules {
        Rules::Points { lobby_size, .. } | Rules::Heats { lobby_size, .. } => {
            lobby_size > MOST_VOTE_CHOICES
        }
        _ => false,
    }
}

/// What follows a write: the journal, what is kept of the server, the pages
/// open on it.
async fn record_write(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Tournois",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
    tell_pages(&member.guild_id, live_updates::TOURNAMENTS);
}

/// `POST /tournaments`: a new draft.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member, |rights| rights.can_configure).await?;
    let details = details(&body)?;
    let channel_id = body.get("channelId").and_then(Value::as_str);
    let channel_id = channel_id.filter(|id| !id.is_empty());
    let draft = ActiveModel {
        guild_id: Set(data_id),
        channel_id: Set(channel_id.map(str::to_string)),
        ..details
    };
    let phases = body.get("phases").unwrap_or(&Value::Null);
    save(&engine, &member, draft, phases).await
}

/// The same from the form of the page. `scheduled_at`: when it should start, in UTC.
pub async fn create_sent(
    engine: &AEngine,
    member: &InGuild,
    mut sent: TournamentDetails,
    scheduled_at: Option<NaiveDateTime>,
    request: &Page,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, member, |rights| rights.can_configure).await?;
    sent.with_numbers_in_limits();
    let form = checked(sent, request).await?;
    let draft = ActiveModel {
        guild_id: Set(data_id),
        channel_id: Set(form.channel_id()),
        ..form.new_row(scheduled_at)
    };
    let phases = form.phases().unwrap_or_default();
    save(engine, member, draft, &phases).await
}

/// Saves `draft` once its channel and its phases are checked.
async fn save(
    engine: &AEngine,
    member: &InGuild,
    draft: ActiveModel,
    phases: &Value,
) -> Result<Response, Failure> {
    let channel_id = draft.channel_id.try_as_ref().and_then(Option::as_deref);
    if let Some(channel_id) = channel_id
        && !channels::is_of_server(channel_id, &member.guild_id).await?
    {
        return Err(bad_request(
            "tournament_bad_channel",
            &t("api.channel_invalid"),
        ));
    }
    let phases = phases::read(phases);
    let has_votes = draft.vote_minutes.try_as_ref() != Some(&0);
    if has_votes && phases.iter().any(is_too_big_to_vote) {
        let most = MOST_VOTE_CHOICES.to_string();
        let why = tf("api.tournament_vote_lobby_too_big", &[&most]);
        return Err(bad_request("tournament_vote_lobby_too_big", &why));
    }
    let row = ActiveModel {
        id: Set(short_id()),
        phases: Set(json!(phases)),
        created_by: Set(Some(member.session.user_id.clone())),
        ..draft
    };
    let saved = row.insert(&engine.db).await?;

    let details = format!("« {} » (brouillon)", saved.title);
    record_write(engine, member, "Création d'un tournoi", &details).await;
    Ok((StatusCode::CREATED, Json(json!({ "id": saved.id }))).into_response())
}

/// What removing a tournament reads of it: its title, its status, its message and
/// its event on Discord.
type Held = (String, String, Option<String>, Option<String>);

/// Whether removing the tournament leaves nothing to do on Discord, nor bets
/// to pay back: a tournament opened again is a draft too.
async fn is_only_here(
    transaction: &DatabaseTransaction,
    id: &str,
    (_, status, message_id, discord_event_id): &Held,
) -> Result<bool, DbErr> {
    if status != DRAFT || message_id.is_some() || discord_event_id.is_some() {
        return Ok(false);
    }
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
    let kept_by = Entity::find_by_id(id)
        .filter(
            Condition::any()
                .add(Expr::exists(open_bets))
                .add(Expr::exists(votes)),
        )
        .count(transaction)
        .await?;
    Ok(kept_by == 0)
}

/// `DELETE /tournaments/{tournament_id}`: its entrants go with it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(TournamentInPath { tournament_id }): Path<TournamentInPath>,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_delete).await?;
    let transaction = db.begin().await?;
    // Held until the end: it may be published or started meanwhile.
    let tournament: Option<Held> = Entity::find_by_id(tournament_id.as_str())
        .select_only()
        .columns([
            Column::Title,
            Column::Status,
            Column::MessageId,
            Column::DiscordEventId,
        ])
        .filter(Column::GuildId.eq(data_id))
        .lock_exclusive()
        .into_tuple()
        .one(&transaction)
        .await?;
    let Some(tournament) = tournament else {
        let why = t("api.tournament_not_found");
        return Err(refused(StatusCode::NOT_FOUND, "tournament_not_found", &why));
    };
    if !is_only_here(&transaction, &tournament_id, &tournament).await? {
        // Let go of first: the bot writes on the same row.
        transaction.rollback().await?;
        return Ok(forward_to_bot(request).await);
    }
    Entity::delete_by_id(tournament_id.as_str())
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    let details = format!("« {} »", tournament.0);
    record_write(&engine, &member, "Suppression d'un tournoi", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
