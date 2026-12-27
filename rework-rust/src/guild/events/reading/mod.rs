//! `GET /events` and `GET /events/{event_id}`: the events of a server, then
//! one of them with its questions, its challenges, its players and those who
//! signed up.
mod shown_parts;

use runique::{prelude::*, translation::t};

use super::{EVENTS, EventInPath};
use base_web::response::Failure;
use entities_community_life::{
    custom_event_registration as registration, event, event_ctf_challenge as challenge,
    event_participant as participant, event_quiz_question as question,
};
use entities_questionnaires::custom_form as form;
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};
use guild_custom_forms::{ShownForm, form_as_json};
use shown_parts::{
    ShownChallenge, ShownEvent, ShownParticipant, ShownProfile, ShownQuestion, ShownRegistration,
    shown_challenge, shown_event, shown_participant, shown_profile, shown_question,
    shown_registration,
};

#[derive(Serialize)]
struct EventsAnswer<'a> {
    events: Vec<ListedEvent<'a>>,
}

#[derive(Serialize)]
struct ListedEvent<'a> {
    #[serde(flatten)]
    event: ShownEvent<'a>,
    #[serde(rename = "_count")]
    count: Counts,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Counts {
    questions: i64,
    ctf_challenges: i64,
    participants: i64,
    registrations: i64,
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
        return Ok(Json(EventsAnswer { events: Vec::new() }).into_response());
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
    let by_event = |counts: Vec<(String, i64)>| counts.into_iter().collect::<HashMap<_, _>>();
    let questions = by_event(questions);
    let challenges = by_event(challenges);
    let participants = by_event(participants);
    let registrations = by_event(registrations);
    let counted = |counts: &HashMap<String, i64>, event: &event::Model| {
        counts.get(&event.id).copied().unwrap_or(0)
    };

    let events = events
        .iter()
        .map(|event| ListedEvent {
            event: shown_event(event),
            count: Counts {
                questions: counted(&questions, event),
                ctf_challenges: counted(&challenges, event),
                participants: counted(&participants, event),
                registrations: counted(&registrations, event),
            },
        })
        .collect();
    Ok(Json(EventsAnswer { events }).into_response())
}

#[derive(Serialize)]
struct EventAnswer<'a> {
    event: WholeEvent<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WholeEvent<'a> {
    #[serde(flatten)]
    event: ShownEvent<'a>,
    questions: Vec<ShownQuestion<'a>>,
    ctf_challenges: Vec<ShownChallenge<'a>>,
    participants: Vec<Player<'a>>,
    registrations: Vec<ShownRegistration<'a>>,
    custom_form: Option<ShownForm<'a>>,
}

#[derive(Serialize)]
struct Player<'a> {
    #[serde(flatten)]
    participant: ShownParticipant<'a>,
    profile: Option<ShownProfile<'a>>,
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
    let form = async {
        match event.form_id.as_deref() {
            Some(form_id) => form::Entity::find_by_id(form_id).one(db).await,
            None => Ok(None),
        }
    };
    let profiles = async {
        if participants.is_empty() {
            return Ok(Vec::new());
        }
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
            .await
    };
    let (form, profiles) = tokio::try_join!(form, profiles)?;
    let profiles: HashMap<(&str, &str), &profile::Model> = profiles
        .iter()
        .map(|profile| {
            let whose = (profile.guild_id.as_str(), profile.user_id.as_str());
            (whose, profile)
        })
        .collect();
    let participants = participants
        .iter()
        .map(|player| Player {
            participant: shown_participant(player),
            profile: profiles
                .get(&(player.guild_id.as_str(), player.user_id.as_str()))
                .map(|profile| shown_profile(profile)),
        })
        .collect();
    let event = WholeEvent {
        event: shown_event(&event),
        questions: questions.iter().map(shown_question).collect(),
        ctf_challenges: challenges.iter().map(shown_challenge).collect(),
        participants,
        registrations: registrations.iter().map(shown_registration).collect(),
        custom_form: form.as_ref().map(form_as_json),
    };
    Ok(Json(EventAnswer { event }).into_response())
}
