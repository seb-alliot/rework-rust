//! `POST /tournaments`: a tournament nobody sees yet, and what is checked of the settings
//! of any.
use runique::chrono::NaiveDateTime;
use runique::prelude::serde_json::{Value, json};
use runique::{
    http::request::Request as Page,
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{
    TOURNAMENTS,
    board::phases::{self, Phase, Rules},
    refused,
};
use crate::{formulaires::TournamentDetails, on_discord::tell_change};
use base_database::db::{now, short_id};
use base_discord::server_content::channels;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::strings_in,
    sent_values::{date_in, number, text},
};
use entities_community_life::tournament::ActiveModel;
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

/// A message holds a button for each choice: four rows of five.
const MOST_VOTE_CHOICES: i64 = 20;

fn bad_request(code: &str, why: &str) -> Failure {
    Failure::Refused(
        StatusCode::BAD_REQUEST,
        json!({ "error": why, "code": code }),
    )
}

/// Refuses a server where the module is off, and who may neither manage the
/// server nor do what `may` asks of the section. Gives the server whose data
/// this one uses.
pub(super) async fn enter(
    db: &ADb,
    member: &InGuild,
    may: fn(Rights) -> bool,
) -> Result<String, Failure> {
    let sections = Sections::of(db, member, TOURNAMENTS).await?;
    if !member.access.can_manage_settings() && !may(sections.rights(TOURNAMENTS)) {
        return Err(sections::admins_only());
    }
    Ok(data_server(db, &member.guild_id).await)
}

/// What the page sends of a tournament, but its channel and its phases. A
/// number that is wrong becomes the usual one, a date that is wrong none.
pub(super) fn details(sent: &Value) -> Result<ActiveModel, Failure> {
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
pub(super) async fn record_write(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    note(engine, member, action, details).await;
    tell_change(engine, &member.guild_id).await;
}

/// The journal alone.
pub(super) async fn note(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Tournois",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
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

pub(super) async fn check_channel(guild_id: &str, channel_id: &str) -> Result<(), Failure> {
    if channels::is_of_server(channel_id, guild_id).await? {
        return Ok(());
    }
    let why = t("api.channel_invalid");
    Err(bad_request("tournament_bad_channel", &why))
}

/// Refuses a date that is gone: nobody could come any more.
pub(super) fn check_start(starts_at: Option<NaiveDateTime>) -> Result<(), Failure> {
    if starts_at.is_some_and(|start| start <= now()) {
        return Err(refused(StatusCode::BAD_REQUEST, "tournament_start_past"));
    }
    Ok(())
}

/// Refuses votes on lobbies that have more players than a message has buttons.
pub(super) fn check_votes(phases: &[Phase]) -> Result<(), Failure> {
    if !phases.iter().any(is_too_big_to_vote) {
        return Ok(());
    }
    let most = MOST_VOTE_CHOICES.to_string();
    let why = tf("api.tournament_vote_lobby_too_big", &[&most]);
    Err(bad_request("tournament_vote_lobby_too_big", &why))
}

/// Saves `draft` once its channel and its phases are checked.
async fn save(
    engine: &AEngine,
    member: &InGuild,
    draft: ActiveModel,
    phases: &Value,
) -> Result<Response, Failure> {
    let channel_id = draft.channel_id.try_as_ref().and_then(Option::as_deref);
    if let Some(channel_id) = channel_id {
        check_channel(&member.guild_id, channel_id).await?;
    }
    check_start(draft.scheduled_at.try_as_ref().copied().flatten())?;
    let phases = phases::read(phases);
    if draft.vote_minutes.try_as_ref() != Some(&0) {
        check_votes(&phases)?;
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
