//! `/api/dashboard/updates`: Kotbo's announcements, open to every signed-in
//! member, with their polls and the feedback they ask for.
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{current_lang, t},
    utils::aliases::ADb,
};
use sea_query::OnConflict;

use crate::{
    auth::signed_in::SignedIn,
    common::{
        db::now,
        format::{is_discord_id, iso_date},
        limits::rate_limiter,
        request::JsonBody,
        response::Failure,
        sent_values::{length, text},
    },
    discord::{emojis::Emojis, server},
    entities::{broadcast_feedback as feedback, broadcast_log, broadcast_poll_vote as vote},
};

/// The status of an announcement that went out.
const SENT: &str = "SENT";
const MOST_UPDATES: u64 = 30;
/// Where an answer comes from when no server is known.
const DASHBOARD: &str = "dashboard";
/// The lengths a feedback may have, in UTF-16 units.
const FEEDBACK_LENGTHS: std::ops::RangeInclusive<usize> = 5..=1500;

/// Votes and feedback a member may send, per minute.
static ANSWERS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(20, 60));

/// An announcement, with what the member answered. Its texts still hold the
/// names of the bot's emojis.
pub struct Update {
    pub id: String,
    pub title: String,
    /// Markdown.
    pub message: String,
    pub color: String,
    pub thumbnail_url: Option<String>,
    pub image_url: Option<String>,
    pub footer: Option<String>,
    pub poll: Option<Poll>,
    /// When its poll or its feedback ends.
    pub closes_at: Option<NaiveDateTime>,
    /// The button asking for a feedback.
    pub feedback_label: Option<String>,
    /// The option the member voted for.
    pub my_vote: Option<i32>,
    pub my_feedbacks: i64,
    pub created_at: NaiveDateTime,
    pub finished_at: Option<NaiveDateTime>,
}

pub struct Poll {
    /// Each option with its votes.
    pub options: Vec<(String, i64)>,
    pub closes_at: Option<NaiveDateTime>,
}

impl Poll {
    /// `None` for an announcement without a poll. `votes` counts them by
    /// announcement and option.
    fn of(update: &broadcast_log::Model, votes: &HashMap<(String, i32), i64>) -> Option<Self> {
        let labels = update.poll_options.as_ref().filter(|it| !it.is_empty())?;
        let options = (0..)
            .zip(labels)
            .map(|(index, label)| {
                let votes = votes.get(&(update.id.clone(), index));
                (label.clone(), votes.copied().unwrap_or(0))
            })
            .collect();
        Some(Self {
            options,
            closes_at: update.poll_closes_at,
        })
    }

    pub fn total(&self) -> i64 {
        self.options.iter().map(|(_, votes)| votes).sum()
    }

    fn shown(&self) -> Value {
        let options: Vec<Value> = self
            .options
            .iter()
            .map(|(label, votes)| json!({ "label": label, "votes": votes }))
            .collect();
        json!({
            "options": options,
            "total": self.total(),
            "closesAt": self.closes_at.as_ref().map(iso_date),
        })
    }
}

impl Update {
    fn shown(&self, emojis: &Emojis) -> Value {
        let labels: Vec<&String> = self
            .poll
            .iter()
            .flat_map(|poll| &poll.options)
            .map(|(label, _)| label)
            .collect();
        json!({
            "id": self.id,
            "title": emojis.draw(&self.title),
            "message": emojis.draw(&self.message),
            "color": self.color,
            "thumbnailUrl": self.thumbnail_url,
            "imageUrl": self.image_url,
            "footerText": self.footer.as_deref().map(|footer| emojis.draw(footer)),
            "pollOptions": labels,
            "pollClosesAt": self.closes_at.as_ref().map(iso_date),
            "feedbackLabel": self.feedback_label,
            "pollResults": self.poll.as_ref().map(Poll::shown),
            "myVote": self.my_vote,
            "myFeedbackCount": self.my_feedbacks,
            "createdAt": iso_date(&self.created_at),
            "finishedAt": self.finished_at.as_ref().map(iso_date),
        })
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let updates = latest(&engine.db, &session.user_id).await?;
    let emojis = Emojis::of_discord().await;
    let updates: Vec<Value> = updates.iter().map(|update| update.shown(&emojis)).collect();
    Ok(Json(json!({ "updates": updates })).into_response())
}

/// The latest announcements as the member `user_id` sees them, in their language.
pub async fn latest(db: &ADb, user_id: &str) -> Result<Vec<Update>, DbErr> {
    let updates = search!(broadcast_log::Entity => Status eq SENT, desc CreatedAt)
        .limit(MOST_UPDATES)
        .all(db)
        .await?;
    if updates.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<&str> = updates.iter().map(|update| update.id.as_str()).collect();
    let my_votes = vote::Entity::find()
        .select_only()
        .columns([vote::Column::BroadcastId, vote::Column::OptionIndex])
        .filter(vote::Column::BroadcastId.is_in(ids.iter().copied()))
        .filter(vote::Column::UserId.eq(user_id))
        .into_tuple::<(String, i32)>()
        .all(db);
    let my_feedbacks = feedback::Entity::find()
        .select_only()
        .column(feedback::Column::BroadcastId)
        .column_as(feedback::Column::Id.count(), "feedbacks")
        .filter(feedback::Column::BroadcastId.is_in(ids.iter().copied()))
        .filter(feedback::Column::UserId.eq(user_id))
        .group_by(feedback::Column::BroadcastId)
        .into_tuple::<(String, i64)>()
        .all(db);
    let (votes, my_votes, my_feedbacks) =
        tokio::try_join!(count_votes(db, &ids), my_votes, my_feedbacks)?;
    let my_votes: HashMap<String, i32> = my_votes.into_iter().collect();
    let my_feedbacks: HashMap<String, i64> = my_feedbacks.into_iter().collect();

    let in_english = current_lang().code() == "en";
    Ok(updates
        .into_iter()
        .map(|update| {
            let poll = Poll::of(&update, &votes);
            let english = in_english
                .then(|| English::of(update.translations.as_ref()))
                .flatten()
                .unwrap_or_default();
            Update {
                poll,
                my_vote: my_votes.get(&update.id).copied(),
                my_feedbacks: my_feedbacks.get(&update.id).copied().unwrap_or(0),
                id: update.id,
                title: english.title.unwrap_or(update.title),
                message: english.message.unwrap_or(update.message),
                footer: english
                    .footer
                    .or(update.footer_text)
                    .filter(|footer| !footer.is_empty()),
                color: update.color,
                thumbnail_url: update.thumbnail_url,
                image_url: update.image_url,
                closes_at: update.poll_closes_at,
                feedback_label: update.feedback_label,
                created_at: update.created_at,
                finished_at: update.finished_at,
            }
        })
        .collect())
}

/// The texts of an announcement in English, French being the usual ones.
#[derive(Default)]
struct English {
    title: Option<String>,
    message: Option<String>,
    footer: Option<String>,
}

impl English {
    /// `None` without a message: the bot sends the French texts then.
    fn of(translations: Option<&Value>) -> Option<Self> {
        let english = translations?.get("en")?;
        let text = |key: &str| {
            let text = english.get(key)?.as_str()?;
            (!text.is_empty()).then(|| text.to_string())
        };
        Some(Self {
            message: Some(text("message")?),
            title: text("title"),
            footer: text("footerText"),
        })
    }
}

/// The votes of the polls `ids`, by announcement and option.
async fn count_votes(db: &ADb, ids: &[&str]) -> Result<HashMap<(String, i32), i64>, DbErr> {
    let votes: Vec<(String, i32, i64)> = vote::Entity::find()
        .select_only()
        .columns([vote::Column::BroadcastId, vote::Column::OptionIndex])
        .column_as(vote::Column::UserId.count(), "votes")
        .filter(vote::Column::BroadcastId.is_in(ids.iter().copied()))
        .group_by(vote::Column::BroadcastId)
        .group_by(vote::Column::OptionIndex)
        .into_tuple()
        .all(db)
        .await?;
    Ok(votes
        .into_iter()
        .map(|(id, option, votes)| ((id, option), votes))
        .collect())
}

#[derive(Deserialize)]
pub struct UpdateInPath {
    update_id: String,
}

/// `POST /updates/{update_id}/vote`: one vote for each member, the last one.
pub async fn vote(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(UpdateInPath { update_id }): Path<UpdateInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    check_pace(&session.user_id)?;
    let db = &engine.db;
    let update = sent(db, &update_id)
        .await?
        .filter(|update| {
            update
                .poll_options
                .as_ref()
                .is_some_and(|it| !it.is_empty())
        })
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.poll_not_found"))?;
    if is_closed(&update) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.poll_closed"));
    }
    let options = update.poll_options.as_ref().map_or(0, Vec::len);
    let option = body
        .get("optionIndex")
        .and_then(Value::as_f64)
        .filter(|index| index.fract() == 0.0 && (0.0..options as f64).contains(index))
        .map(|index| index as i32)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.poll_option_invalid"))?;

    let written = vote::ActiveModel {
        broadcast_id: Set(update.id.clone()),
        guild_id: Set(server_of(&body, &session.user_id).await),
        user_id: Set(session.user_id),
        option_index: Set(option),
        created_at: Set(now()),
        updated_at: Set(now()),
    };
    vote::Entity::insert(written)
        .on_conflict(
            OnConflict::columns([vote::Column::BroadcastId, vote::Column::UserId])
                .update_columns([
                    vote::Column::OptionIndex,
                    vote::Column::GuildId,
                    vote::Column::UpdatedAt,
                ])
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;

    let votes = count_votes(db, &[update.id.as_str()]).await?;
    let results = Poll::of(&update, &votes);
    Ok(Json(json!({
        "ok": true,
        "myVote": option,
        "pollResults": results.as_ref().map(Poll::shown),
    }))
    .into_response())
}

/// `POST /updates/{update_id}/feedback`: a member may leave several.
pub async fn leave_feedback(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(UpdateInPath { update_id }): Path<UpdateInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    check_pace(&session.user_id)?;
    let update = sent(&engine.db, &update_id)
        .await?
        .filter(|update| {
            update
                .feedback_label
                .as_ref()
                .is_some_and(|it| !it.is_empty())
        })
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.feedback_not_found"))?;
    if is_closed(&update) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.feedback_closed"));
    }
    let content = text(body.get("content"));
    if !FEEDBACK_LENGTHS.contains(&length(content)) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.feedback_length"));
    }

    feedback::ActiveModel {
        broadcast_id: Set(update.id),
        guild_id: Set(server_of(&body, &session.user_id).await),
        user_id: Set(session.user_id),
        content: Set(content.to_string()),
        ..Default::default()
    }
    .insert(&engine.db)
    .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// The announcement `id`, unless it didn't go out.
async fn sent(db: &ADb, id: &str) -> Result<Option<broadcast_log::Model>, DbErr> {
    search!(broadcast_log::Entity => Id eq id, Status eq SENT)
        .first(db)
        .await
}

fn is_closed(update: &broadcast_log::Model) -> bool {
    update.poll_closes_at.is_some_and(|at| at <= now())
}

/// The server the member answers from. The results are counted by server: one
/// they aren't on doesn't get their vote.
async fn server_of(body: &Value, user_id: &str) -> String {
    let sent = body.get("guildId").and_then(Value::as_str);
    let Some(guild_id) = sent.filter(|id| is_discord_id(id)) else {
        return DASHBOARD.to_string();
    };
    let is_member = server::member(guild_id, user_id)
        .await
        .is_ok_and(|member| member.is_some());
    if is_member { guild_id } else { DASHBOARD }.to_string()
}

fn check_pace(user_id: &str) -> Result<(), Failure> {
    if ANSWERS.is_allowed(user_id) {
        Ok(())
    } else {
        Err(refused(
            StatusCode::TOO_MANY_REQUESTS,
            "api.too_many_requests_moment",
        ))
    }
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
