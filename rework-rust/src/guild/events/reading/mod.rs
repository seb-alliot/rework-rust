//! `GET /events` and `GET /events/{event_id}`: the events of a server, then
//! one of them with its questions, its challenges, its players and those who
//! signed up.
mod shown_parts;

use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::{EVENTS, EventInPath};
use base::common::web::response::Failure;
use entities_community_life::{
    custom_event_registration as registration, event, event_ctf_challenge as challenge,
    event_participant as participant, event_quiz_question as question,
};
use entities_questionnaires::custom_form as form;
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};
use guild_custom_forms::form_as_json;
use shown_parts::{
    shown_challenge, shown_event, shown_participant, shown_profile, shown_question,
    shown_registration,
};

#[derive(Serialize)]
pub struct EventsAnswer {
    pub events: Vec<Value>,
}

/// `GET /events`: the latest first, each with what it counts.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, EVENTS).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let events = event::Entity::find()
        .filter(event::Column::GuildId.eq(data_id))
        .order_by_desc(event::Column::CreatedAt)
        .all(db)
        .await?;
    if events.is_empty() {
        return Ok(Json(json!({ "events": [] })).into_response());
    }
    let ids = || events.iter().map(|event| event.id.as_str());
    let (questions, challenges, participants, registrations) = tokio::try_join!(
        question::Entity::find()
            .select_only()
            .column(question::Column::EventId)
            .column_as(question::Column::Id.count(), "count")
            .filter(question::Column::EventId.is_in(ids()))
            .group_by(question::Column::EventId)
            .into_tuple::<(String, i64)>()
            .all(db),
        challenge::Entity::find()
            .select_only()
            .column(challenge::Column::EventId)
            .column_as(challenge::Column::Id.count(), "count")
            .filter(challenge::Column::EventId.is_in(ids()))
            .group_by(challenge::Column::EventId)
            .into_tuple::<(String, i64)>()
            .all(db),
        participant::Entity::find()
            .select_only()
            .column(participant::Column::EventId)
            .column_as(participant::Column::Id.count(), "count")
            .filter(participant::Column::EventId.is_in(ids()))
            .group_by(participant::Column::EventId)
            .into_tuple::<(String, i64)>()
            .all(db),
        registration::Entity::find()
            .select_only()
            .column(registration::Column::EventId)
            .column_as(registration::Column::Id.count(), "count")
            .filter(registration::Column::EventId.is_in(ids()))
            .group_by(registration::Column::EventId)
            .into_tuple::<(String, i64)>()
            .all(db),
    )?;
    let counted = |counts: &[(String, i64)], event: &event::Model| {
        counts
            .iter()
            .find(|(event_id, _)| *event_id == event.id)
            .map_or(0, |(_, count)| *count)
    };

    let events: Vec<_> = events
        .iter()
        .map(|event| {
            let mut shown = shown_event(event);
            shown["_count"] = json!({
                "questions": counted(&questions, event),
                "ctfChallenges": counted(&challenges, event),
                "participants": counted(&participants, event),
                "registrations": counted(&registrations, event),
            });
            shown
        })
        .collect();
    Ok(Json(EventsAnswer { events }).into_response())
}

#[derive(Serialize)]
pub struct EventAnswer {
    pub event: Value,
}

/// `GET /events/{event_id}`: the players by score, the earliest to reach it
/// first.
pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(EventInPath { event_id }): Path<EventInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, EVENTS).await?;
    let data_id = data_server(db, &member.guild_id).await;
    // An event of another server opens nothing: an identifier alone isn't enough.
    let event = event::Entity::find_by_id(event_id.as_str())
        .filter(event::Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    let Some(event) = event else {
        let why = t("api.event_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let (questions, challenges, participants, registrations) = tokio::try_join!(
        question::Entity::find()
            .filter(question::Column::EventId.eq(event_id.as_str()))
            .order_by_asc(question::Column::SortOrder)
            .all(db),
        challenge::Entity::find()
            .filter(challenge::Column::EventId.eq(event_id.as_str()))
            .order_by_asc(challenge::Column::SortOrder)
            .all(db),
        participant::Entity::find()
            .filter(participant::Column::EventId.eq(event_id.as_str()))
            .order_by_desc(participant::Column::Score)
            .order_by_asc(participant::Column::LastSolveAt)
            .all(db),
        registration::Entity::find()
            .filter(registration::Column::EventId.eq(event_id.as_str()))
            .order_by_asc(registration::Column::CreatedAt)
            .all(db),
    )?;
    let form = match event.form_id.as_deref() {
        Some(form_id) => form::Entity::find_by_id(form_id).one(db).await?,
        None => None,
    };
    let profiles = if participants.is_empty() {
        Vec::new()
    } else {
        let servers: HashSet<&str> = participants
            .iter()
            .map(|player| player.guild_id.as_str())
            .collect();
        profile::Entity::find()
            .filter(profile::Column::GuildId.is_in(servers))
            .filter(
                profile::Column::UserId
                    .is_in(participants.iter().map(|player| player.user_id.as_str())),
            )
            .all(db)
            .await?
    };
    let profile_of = |player: &participant::Model| {
        profiles.iter().find(|profile| {
            profile.guild_id == player.guild_id && profile.user_id == player.user_id
        })
    };

    let participants: Vec<Value> = participants
        .iter()
        .map(|player| {
            let mut shown = shown_participant(player);
            shown["profile"] = profile_of(player).map(shown_profile).into();
            shown
        })
        .collect();
    let mut shown = shown_event(&event);
    shown["questions"] = questions
        .iter()
        .map(shown_question)
        .collect::<Vec<Value>>()
        .into();
    shown["ctfChallenges"] = challenges
        .iter()
        .map(shown_challenge)
        .collect::<Vec<Value>>()
        .into();
    shown["participants"] = participants.into();
    shown["registrations"] = registrations
        .iter()
        .map(shown_registration)
        .collect::<Vec<Value>>()
        .into();
    shown["customForm"] = form.as_ref().map(form_as_json).into();
    Ok(Json(EventAnswer { event: shown }).into_response())
}
