//! `POST /tournaments` and `DELETE /tournaments/{tournament_id}`: a tournament
//! nobody sees yet, created and removed. One that has something on Discord (its
//! message, an event, votes, bets to pay back) is removed by the bot.
use runique::axum::{body::Body, http};
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};
use sea_orm::{DatabaseTransaction, TransactionTrait};

use super::{
    TOURNAMENTS, TournamentInPath,
    board::phases::{self, Phase, Rules, whole},
};
use crate::{
    bot::relay::forward_to_bot,
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::short_id,
        format::{is_discord_id, strings_in},
        request::JsonBody,
        response::Failure,
        sent_values::{date_in, length, number, text},
    },
    discord::channels,
    entities::{
        tournament::{ActiveModel, Column, Entity, Model},
        tournament_bet as bet, tournament_vote as vote,
    },
    guild::{
        access::{InGuild, Own},
        features::{
            rights::Rights,
            sections::{self, Sections},
        },
        journal,
        network::data_server,
    },
    routes::bot_rust::live_updates::{self, tell_pages},
};

const DRAFT: &str = "DRAFT";
const LONGEST_TITLE: usize = 100;
const LONGEST_DESCRIPTION: usize = 2000;
const MOST_ENTRANTS: i64 = 1024;
const MOST_ROLES: usize = 10;
const MOST_IN_A_TEAM: i64 = 10;
/// How long a vote may last, in minutes.
const VOTE_MINUTES: [f64; 9] = [
    15.0, 30.0, 60.0, 180.0, 360.0, 720.0, 1440.0, 2880.0, 4320.0,
];
/// A message holds a button for each choice: four rows of five.
const MOST_VOTE_CHOICES: i64 = 20;

fn refused(status: StatusCode, code: &str, why: &str) -> Failure {
    Failure::Refused(status, json!({ "error": why, "code": code }))
}

fn wrong(code: &str, why: &str) -> Failure {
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

/// The roles of a list, each once.
fn roles(sent: Option<&Value>) -> Vec<String> {
    let mut roles: Vec<String> = Vec::new();
    for id in sent.into_iter().flat_map(strings_in) {
        if is_discord_id(id) && roles.iter().all(|kept| kept != id) {
            roles.push(id.to_string());
        }
    }
    roles.truncate(MOST_ROLES);
    roles
}

/// What the page sends of a tournament, but its channel and its phases. A
/// number that is wrong becomes the usual one, a date that is wrong none.
fn details(sent: &Value) -> Result<ActiveModel, Failure> {
    let bad = |key: &str| wrong("tournament_bad_details", &t(key));
    let title = text(sent.get("title"));
    if title.is_empty() {
        return Err(bad("api.tournament_title_missing"));
    }
    if length(title) > LONGEST_TITLE {
        return Err(bad("api.tournament_title_too_long"));
    }
    let description = text(sent.get("description"));
    if length(description) > LONGEST_DESCRIPTION {
        return Err(bad("api.tournament_description_too_long"));
    }
    let start = sent.get("scheduledAt").and_then(Value::as_str);
    // Without a vote, the staff enters the results.
    let vote_minutes = number(sent.get("voteMinutes"))
        .filter(|minutes| VOTE_MINUTES.contains(minutes))
        .map_or(0, |minutes| minutes as i32);
    let count = |name: &str, limits, usual| whole(sent.get(name), limits, usual) as i32;
    Ok(ActiveModel {
        title: Set(title.to_string()),
        description: Set(description.to_string()),
        // 0 for as many as want to play.
        max_entrants: Set(count("maxEntrants", 0..=MOST_ENTRANTS, 0)),
        required_role_ids: Set(Some(roles(sent.get("requiredRoleIds")))),
        result_role_ids: Set(Some(roles(sent.get("resultRoleIds")))),
        scheduled_at: Set(start.and_then(date_in)),
        vote_minutes: Set(vote_minutes),
        votes_at_once: Set(count("votesAtOnce", 1..=10, 4)),
        team_size: Set(count("teamSize", 1..=MOST_IN_A_TEAM, 1)),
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
async fn written(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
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
    let db = &engine.db;
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let details = details(&body)?;
    let channel_id = body.get("channelId").and_then(Value::as_str);
    let channel_id = channel_id.filter(|id| !id.is_empty());
    if let Some(channel_id) = channel_id
        && !channels::is_of_server(channel_id, &member.guild_id).await?
    {
        return Err(wrong("tournament_bad_channel", &t("api.channel_invalid")));
    }
    let phases = phases::read(body.get("phases").unwrap_or(&Value::Null));
    let has_votes = details.vote_minutes.try_as_ref() != Some(&0);
    if has_votes && phases.iter().any(is_too_big_to_vote) {
        let most = MOST_VOTE_CHOICES.to_string();
        let why = tf("api.tournament_vote_lobby_too_big", &[&most]);
        return Err(wrong("tournament_vote_lobby_too_big", &why));
    }
    let row = ActiveModel {
        id: Set(short_id()),
        guild_id: Set(data_id),
        channel_id: Set(channel_id.map(str::to_string)),
        phases: Set(json!(phases)),
        created_by: Set(Some(member.session.user_id.clone())),
        ..details
    };
    let saved = row.insert(db).await?;

    let details = format!("« {} » (brouillon)", saved.title);
    written(&engine, &member, "Création d'un tournoi", &details).await;
    Ok((StatusCode::CREATED, Json(json!({ "id": saved.id }))).into_response())
}

/// Whether removing the tournament leaves nothing to do on Discord, nor bets
/// to pay back: a tournament opened again is a draft too.
async fn is_only_here(
    transaction: &DatabaseTransaction,
    tournament: &Model,
) -> Result<bool, DbErr> {
    if tournament.status != DRAFT
        || tournament.message_id.is_some()
        || tournament.discord_event_id.is_some()
    {
        return Ok(false);
    }
    let id = tournament.id.as_str();
    let open_bets = bet::Entity::find()
        .filter(bet::Column::TournamentId.eq(id))
        .filter(bet::Column::ClosedAt.is_null())
        .count(transaction)
        .await?;
    let votes = vote::Entity::find()
        .filter(vote::Column::TournamentId.eq(id))
        .count(transaction)
        .await?;
    Ok(open_bets == 0 && votes == 0)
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
    let tournament = Entity::find_by_id(tournament_id.as_str())
        .filter(Column::GuildId.eq(data_id))
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(tournament) = tournament else {
        let why = t("api.tournament_not_found");
        return Err(refused(StatusCode::NOT_FOUND, "tournament_not_found", &why));
    };
    if !is_only_here(&transaction, &tournament).await? {
        // Let go of first: the bot writes on the same row.
        transaction.rollback().await?;
        return Ok(forward_to_bot(request).await);
    }
    Entity::delete_by_id(tournament_id.as_str())
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    let details = format!("« {} »", tournament.title);
    written(&engine, &member, "Suppression d'un tournoi", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
