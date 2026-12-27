//! `/staff/polls`: what the staff votes on. Reading, voting and closing;
//! opening a poll announces it on Discord and stays with the bot.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::OnConflict;

use crate::{enter, record_write, refused};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::IsoDate, sent_values::text};
use entities_team::{
    staff_member, staff_poll as poll, staff_poll::PollStatus, staff_poll_option as option,
    staff_poll_vote as vote,
};
use guild_core::{
    access::{InGuild, Own},
    network::data_server,
};
use guild_tutoring::by_owner;

#[derive(Deserialize)]
pub struct PollInPath {
    poll_id: String,
}

/// A line of the staff, its account and its names.
type StaffLine = (String, String, Option<String>, Option<String>);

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

#[derive(Serialize)]
pub struct PollsAnswer<'a> {
    pub polls: Vec<ShownPoll<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPoll<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub author_user_id: &'a str,
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub is_anonymous: bool,
    pub closes_at: Option<IsoDate>,
    pub status: &'a str,
    pub created_at: IsoDate,
    pub updated_at: IsoDate,
    pub options: Vec<ListedPollOption<'a>>,
    pub author: Option<PollAuthor<'a>>,
    pub votes: Vec<ListedPollVote<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedPollVote<'a> {
    pub staff_user_id: &'a str,
    pub option_id: &'a str,
    pub staff_member: Option<Voter<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PollAuthor<'a> {
    pub username: Option<&'a str>,
    pub display_name: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Voter<'a> {
    pub user_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedPollOption<'a> {
    pub id: &'a str,
    pub poll_id: &'a str,
    pub text: &'a str,
    pub sort_order: i32,
    #[serde(rename = "_count")]
    pub _count: ListedPollCount,
}

#[derive(Serialize)]
pub struct ListedPollCount {
    pub votes: usize,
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

    let mut options = by_owner(&options, |option| &option.poll_id);
    let mut votes = by_owner(&votes, |vote| &vote.poll_id);
    let polls = polls
        .iter()
        .map(|poll| {
            let votes = votes.remove(poll.id.as_str()).unwrap_or_default();
            let options = options.remove(poll.id.as_str()).unwrap_or_default();
            shown(poll, &options, &votes, &staff)
        })
        .collect();
    Ok(Json(PollsAnswer { polls }).into_response())
}

fn shown<'a>(
    poll: &'a poll::Model,
    options: &[&'a option::Model],
    votes: &[&'a vote::Model],
    staff: &HashMap<&str, &'a StaffLine>,
) -> ShownPoll<'a> {
    let options = options
        .iter()
        .map(|option| {
            let chosen = votes.iter().filter(|vote| vote.option_id == option.id);
            ListedPollOption {
                id: &option.id,
                poll_id: &option.poll_id,
                text: &option.text,
                sort_order: option.sort_order,
                _count: ListedPollCount {
                    votes: chosen.count(),
                },
            }
        })
        .collect();
    let votes = votes
        .iter()
        .map(|vote| {
            let voter = staff.get(vote.staff_user_id.as_str());
            ListedPollVote {
                staff_user_id: &vote.staff_user_id,
                option_id: &vote.option_id,
                staff_member: voter.map(|(_, user_id, ..)| Voter { user_id }),
            }
        })
        .collect();
    let author = staff.get(poll.author_user_id.as_str());
    ShownPoll {
        id: &poll.id,
        guild_id: &poll.guild_id,
        author_user_id: &poll.author_user_id,
        title: &poll.title,
        description: poll.description.as_deref(),
        is_anonymous: poll.is_anonymous,
        closes_at: poll.closes_at.map(IsoDate),
        status: poll.status.db_value(),
        created_at: IsoDate(poll.created_at),
        updated_at: IsoDate(poll.updated_at),
        options,
        author: author.map(|(_, _, username, display_name)| PollAuthor {
            username: username.as_deref(),
            display_name: display_name.as_deref(),
        }),
        votes,
    }
}

#[derive(Serialize)]
pub struct VoteAnswer<'a> {
    pub vote: ShownVote<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownVote<'a> {
    pub id: &'a str,
    pub poll_id: &'a str,
    pub option_id: &'a str,
    pub staff_user_id: &'a str,
    pub created_at: IsoDate,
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

    // Read together, then looked at one after the other: the first one missing
    // is the one refused.
    let asked = poll::Entity::find()
        .select_only()
        .columns([poll::Column::Status, poll::Column::ClosesAt])
        .filter(poll::Column::Id.eq(poll_id))
        .filter(poll::Column::GuildId.eq(data_id.as_str()))
        .into_tuple::<(PollStatus, Option<NaiveDateTime>)>()
        .one(db);
    let offered = option::Entity::find()
        .filter(option::Column::Id.eq(option_id))
        .filter(option::Column::PollId.eq(poll_id))
        .count(db);
    let voter = staff_line(db, &data_id, &member.session.user_id);
    let (voter, asked, offered) = tokio::try_join!(voter, asked, offered)?;
    let Some(voter) = voter else {
        return Err(refused(StatusCode::FORBIDDEN, "api.poll_voter_not_staff"));
    };
    let Some((status, closes_at)) = asked else {
        return Err(refused(StatusCode::NOT_FOUND, "api.poll_not_found"));
    };
    if status != PollStatus::Open {
        return Err(refused(StatusCode::BAD_REQUEST, "api.poll_closed"));
    }
    if closes_at.is_some_and(|end| end <= now()) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.poll_expired"));
    }
    if offered == 0 {
        return Err(refused(StatusCode::BAD_REQUEST, "api.poll_option_unknown"));
    }

    let cast = vote::Entity::insert(vote::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        poll_id: Set(poll_id.to_string()),
        option_id: Set(option_id.to_string()),
        staff_user_id: Set(voter),
        created_at: Set(now()),
    })
    .on_conflict(
        OnConflict::columns([vote::Column::PollId, vote::Column::StaffUserId])
            .update_column(vote::Column::OptionId)
            .to_owned(),
    )
    .exec_with_returning(db)
    .await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(VoteAnswer {
        vote: ShownVote {
            id: &cast.id,
            poll_id: &cast.poll_id,
            option_id: &cast.option_id,
            staff_user_id: &cast.staff_user_id,
            created_at: IsoDate(cast.created_at),
        },
    })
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
    record_write(&engine, &member, "Clôture sondage staff", &details).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
