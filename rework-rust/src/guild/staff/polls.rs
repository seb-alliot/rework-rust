//! `/staff/polls`: what the staff votes on. Reading, voting and closing;
//! opening a poll announces it on Discord and stays with the bot.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_query::OnConflict;

use super::enter;
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{db::now, format::iso_date, request::JsonBody, response::Failure, sent_values::text},
    entities::{
        staff_member,
        staff_poll::{self as poll, PollStatus},
        staff_poll_option as option, staff_poll_vote as vote,
    },
    guild::{
        access::{InGuild, Own},
        journal,
        network::data_server,
    },
};

const JOURNAL: &str = "Staff Management";
/// Every vote counts the same.
const WEIGHT: f64 = 1.0;

#[derive(Deserialize)]
pub struct PollInPath {
    poll_id: String,
}

fn refused(status: StatusCode, why: &'static str) -> Failure {
    Failure::refused(status, &t(why))
}

/// The line of `user_id` in the staff of the server, the oldest one where an
/// old database kept two.
async fn staff_line(db: &ADb, data_id: &str, user_id: &str) -> Result<Option<String>, DbErr> {
    staff_member::Entity::find()
        .select_only()
        .column(staff_member::Column::Id)
        .filter(staff_member::Column::GuildId.eq(data_id))
        .filter(staff_member::Column::UserId.eq(user_id))
        .order_by_asc(staff_member::Column::CreatedAt)
        .into_tuple::<String>()
        .one(db)
        .await
}

/// `GET /staff/polls`, the latest first, each with its options, the number
/// of votes of each and who voted what.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let polls = poll::Entity::find()
        .filter(poll::Column::GuildId.eq(data_id))
        .order_by_desc(poll::Column::CreatedAt)
        .all(db)
        .await?;
    let poll_ids: Vec<&str> = polls.iter().map(|poll| poll.id.as_str()).collect();

    let options = option::Entity::find()
        .filter(option::Column::PollId.is_in(poll_ids.iter().copied()))
        .order_by_asc(option::Column::SortOrder)
        .all(db);
    let votes = vote::Entity::find()
        .filter(vote::Column::PollId.is_in(poll_ids.iter().copied()))
        .order_by_asc(vote::Column::CreatedAt)
        .all(db);
    let (options, votes) = tokio::try_join!(options, votes)?;

    // Authors and voters are lines of the staff: their names and Discord
    // accounts are read in one go.
    let staff_ids: HashSet<&str> = polls
        .iter()
        .map(|poll| poll.author_user_id.as_str())
        .chain(votes.iter().map(|vote| vote.staff_user_id.as_str()))
        .collect();
    type StaffLine = (String, String, Option<String>, Option<String>);
    let staff: Vec<StaffLine> = staff_member::Entity::find()
        .select_only()
        .columns([
            staff_member::Column::Id,
            staff_member::Column::UserId,
            staff_member::Column::Username,
            staff_member::Column::DisplayName,
        ])
        .filter(staff_member::Column::Id.is_in(staff_ids))
        .into_tuple()
        .all(db)
        .await?;
    let staff: HashMap<&str, &StaffLine> =
        staff.iter().map(|line| (line.0.as_str(), line)).collect();

    let polls: Vec<Value> = polls
        .iter()
        .map(|poll| {
            let votes: Vec<&vote::Model> = votes
                .iter()
                .filter(|vote| vote.poll_id == poll.id)
                .collect();
            let options: Vec<Value> = options
                .iter()
                .filter(|option| option.poll_id == poll.id)
                .map(|option| {
                    let chosen = votes.iter().filter(|vote| vote.option_id == option.id);
                    json!({
                        "id": option.id,
                        "pollId": option.poll_id,
                        "text": option.text,
                        "sortOrder": option.sort_order,
                        "_count": { "votes": chosen.count() },
                    })
                })
                .collect();
            let votes: Vec<Value> = votes
                .iter()
                .map(|vote| {
                    let voter = staff.get(vote.staff_user_id.as_str());
                    json!({
                        "staffUserId": vote.staff_user_id,
                        "optionId": vote.option_id,
                        "weight": vote.weight,
                        "staffMember": voter.map(|(_, user_id, ..)| json!({ "userId": user_id })),
                    })
                })
                .collect();
            let author = staff.get(poll.author_user_id.as_str());
            json!({
                "id": poll.id,
                "guildId": poll.guild_id,
                "authorUserId": poll.author_user_id,
                "title": poll.title,
                "description": poll.description,
                "isAnonymous": poll.is_anonymous,
                "closesAt": poll.closes_at.as_ref().map(iso_date),
                "status": poll.status.db_value(),
                "createdAt": iso_date(&poll.created_at),
                "updatedAt": iso_date(&poll.updated_at),
                "options": options,
                "author": author.map(|(_, _, username, display_name)| {
                    json!({ "username": username, "displayName": display_name })
                }),
                "votes": votes,
            })
        })
        .collect();
    Ok(Json(json!({ "polls": polls })).into_response())
}

/// `POST /staff/polls/vote`: `{ pollId, optionId }`. Any member of the staff
/// votes, once: voting again moves the vote.
pub async fn cast_vote(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let poll_id = text(sent.get("pollId"));
    let option_id = text(sent.get("optionId"));
    if poll_id.is_empty() || option_id.is_empty() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.poll_vote_incomplete"));
    }
    let data_id = data_server(db, &member.guild_id).await;

    let Some(voter) = staff_line(db, &data_id, &member.session.user_id).await? else {
        return Err(refused(StatusCode::FORBIDDEN, "api.poll_voter_not_staff"));
    };
    let Some(poll) = poll::Entity::find()
        .filter(poll::Column::Id.eq(poll_id))
        .filter(poll::Column::GuildId.eq(data_id))
        .one(db)
        .await?
    else {
        return Err(refused(StatusCode::NOT_FOUND, "api.poll_not_found"));
    };
    if poll.status != PollStatus::Open {
        return Err(refused(StatusCode::BAD_REQUEST, "api.poll_closed"));
    }
    if poll.closes_at.is_some_and(|end| end <= now()) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.poll_expired"));
    }
    let offered = option::Entity::find()
        .filter(option::Column::Id.eq(option_id))
        .filter(option::Column::PollId.eq(poll.id.as_str()))
        .count(db)
        .await?;
    if offered == 0 {
        return Err(refused(StatusCode::BAD_REQUEST, "api.poll_option_unknown"));
    }

    vote::Entity::insert(vote::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        poll_id: Set(poll.id.clone()),
        option_id: Set(option_id.to_string()),
        staff_user_id: Set(voter.clone()),
        weight: Set(WEIGHT),
        created_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([vote::Column::PollId, vote::Column::StaffUserId])
            .update_columns([vote::Column::OptionId, vote::Column::Weight])
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    let cast = vote::Entity::find()
        .filter(vote::Column::PollId.eq(poll.id.as_str()))
        .filter(vote::Column::StaffUserId.eq(voter))
        .one(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("staff_poll_votes of {}", poll.id)))?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "vote": {
        "id": cast.id,
        "pollId": cast.poll_id,
        "optionId": cast.option_id,
        "staffUserId": cast.staff_user_id,
        "weight": cast.weight,
        "createdAt": iso_date(&cast.created_at),
    } }))
    .into_response())
}

/// `PATCH /staff/polls/{poll_id}/close`. For administrators.
pub async fn close(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PollInPath { poll_id }): Path<PollInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let closed = poll::Entity::update_many()
        .set(poll::ActiveModel {
            status: Set(PollStatus::Closed),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(poll::Column::Id.eq(poll_id.as_str()))
        .filter(poll::Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if closed.rows_affected == 0 {
        return Err(refused(StatusCode::NOT_FOUND, "api.poll_not_found"));
    }

    let details = format!("Sondage clôturé: {poll_id}");
    let entry = journal::Entry {
        module: JOURNAL,
        action: "Clôture sondage staff",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
