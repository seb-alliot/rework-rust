//! `/date-polls`: the times the staff is asked about before a meeting or a
//! call. Reading, voting and deleting; a new one tells who is invited, and
//! closing it plans the meeting or the call: both stay with the bot.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::OnConflict;

use super::staff_only;
use crate::refused;
use base_bot::told::live_updates::{self, tell_pages};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::IsoDate, sent_values::date};
use entities_team::{date_poll as poll, date_poll_vote as vote};
use guild_core::access::{InGuild, Own};

/// The older ones are no longer shown.
const MOST_SHOWN: u64 = 30;
const OPEN: &str = "OPEN";

#[derive(Deserialize)]
pub struct DatePollInPath {
    poll_id: String,
}

#[derive(Serialize)]
pub struct DatePollsAnswer {
    pub polls: Vec<ShownDatePoll>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDatePoll {
    id: String,
    guild_id: String,
    title: String,
    description: Option<String>,
    kind: String,
    duration_min: i32,
    slots: Vec<IsoDate>,
    creator_id: String,
    invitee_ids: Vec<String>,
    status: String,
    chosen_slot: Option<IsoDate>,
    created_at: IsoDate,
    votes: Vec<ShownDateVote>,
    /// One by slot, in the order of `slots`.
    scores: Vec<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDateVote {
    id: String,
    poll_id: String,
    user_id: String,
    yes: Vec<IsoDate>,
    maybe: Vec<IsoDate>,
}

fn written(slots: &Option<Vec<NaiveDateTime>>) -> Vec<IsoDate> {
    slots.iter().flatten().copied().map(IsoDate).collect()
}

/// A yes is worth two maybes: a time that suits everyone goes before one they
/// would all rather avoid.
fn score_of(votes: &[vote::Model], slot: &NaiveDateTime) -> usize {
    let has = |slots: &Option<Vec<NaiveDateTime>>| slots.iter().flatten().any(|at| at == slot);
    votes
        .iter()
        .map(|vote| match () {
            () if has(&vote.yes) => 2,
            () if has(&vote.maybe) => 1,
            () => 0,
        })
        .sum()
}

fn shown(poll: poll::Model, votes: Vec<vote::Model>) -> ShownDatePoll {
    ShownDatePoll {
        scores: poll
            .slots
            .iter()
            .flatten()
            .map(|slot| score_of(&votes, slot))
            .collect(),
        votes: votes
            .into_iter()
            .map(|vote| ShownDateVote {
                yes: written(&vote.yes),
                maybe: written(&vote.maybe),
                id: vote.id,
                poll_id: vote.poll_id,
                user_id: vote.user_id,
            })
            .collect(),
        slots: written(&poll.slots),
        chosen_slot: poll.chosen_slot.map(IsoDate),
        created_at: IsoDate(poll.created_at),
        id: poll.id,
        guild_id: poll.guild_id,
        title: poll.title,
        description: poll.description,
        kind: poll.kind,
        duration_min: poll.duration_min,
        creator_id: poll.creator_id,
        invitee_ids: poll.invitee_ids.unwrap_or_default(),
        status: poll.status,
    }
}

/// `GET /date-polls`: the latest first, for the staff.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = staff_only(db, &member).await?;
    let polls = poll::Entity::find()
        .filter(poll::Column::GuildId.eq(data_id))
        .order_by_desc(poll::Column::CreatedAt)
        .limit(MOST_SHOWN)
        .all(db)
        .await?;
    let ids = polls.iter().map(|poll| poll.id.as_str());
    let votes = vote::Entity::find()
        .filter(vote::Column::PollId.is_in(ids))
        .all(db)
        .await?;
    let mut votes_of: HashMap<String, Vec<vote::Model>> = HashMap::new();
    for vote in votes {
        votes_of.entry(vote.poll_id.clone()).or_default().push(vote);
    }
    let polls = polls
        .into_iter()
        .map(|poll| {
            let votes = votes_of.remove(&poll.id).unwrap_or_default();
            shown(poll, votes)
        })
        .collect();
    Ok(Json(DatePollsAnswer { polls }).into_response())
}

/// The status of the poll `id`, and the times it asks about.
async fn status_and_slots(
    db: &ADb,
    data_id: &str,
    id: &str,
) -> Result<(String, Option<Vec<NaiveDateTime>>), Failure> {
    let poll = poll::Entity::find_by_id(id)
        .select_only()
        .columns([poll::Column::Status, poll::Column::Slots])
        .filter(poll::Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    poll.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.date_poll_not_found"))
}

/// `POST /date-polls/{poll_id}/vote`: `{ yes, maybe }`, the times that suit
/// the member. They replace those given before.
pub async fn vote(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(DatePollInPath { poll_id }): Path<DatePollInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = staff_only(db, &member).await?;
    let (status, slots) = status_and_slots(db, &data_id, &poll_id).await?;
    if status != OPEN {
        return Err(refused(StatusCode::BAD_REQUEST, "api.date_poll_closed"));
    }
    let slots = slots.unwrap_or_default();
    let given = |name: &str| -> Vec<NaiveDateTime> {
        let sent = sent[name].as_array().into_iter().flatten();
        sent.filter_map(date)
            .filter(|slot| slots.contains(slot))
            .collect()
    };
    let yes = given("yes");
    let mut maybe = given("maybe");
    maybe.retain(|slot| !yes.contains(slot));

    vote::Entity::insert(vote::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        poll_id: Set(poll_id),
        user_id: Set(member.session.user_id.clone()),
        yes: Set(Some(yes)),
        maybe: Set(Some(maybe)),
    })
    .on_conflict(
        OnConflict::columns([vote::Column::PollId, vote::Column::UserId])
            .update_columns([vote::Column::Yes, vote::Column::Maybe])
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /date-polls/{poll_id}`: by who asked, or an administrator.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(DatePollInPath { poll_id }): Path<DatePollInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = staff_only(db, &member).await?;
    let mut removed = poll::Entity::delete_many()
        .filter(poll::Column::Id.eq(poll_id))
        .filter(poll::Column::GuildId.eq(data_id));
    if !member.access.can_manage_settings() {
        removed = removed.filter(poll::Column::CreatorId.eq(member.session.user_id.as_str()));
    }
    if removed.exec(db).await?.rows_affected == 0 {
        return Err(refused(StatusCode::BAD_REQUEST, "api.date_poll_not_found"));
    }
    tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(Json(json!({ "ok": true })).into_response())
}
