//! The votes of the members, and what they write back.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use super::{
    DASHBOARD, UpdateInPath,
    announcement::{Poll, count_votes, is_closed, sent_announcement},
    refused,
};
use base::{
    auth::signed_in::SignedIn,
    common::{
        database::db::now,
        web::{
            limits::rate_limiter,
            request::JsonBody,
            response::Failure,
            sent_values::{length, text},
        },
        writing::format::is_discord_id,
    },
    discord::server_content::server,
};
use entities_kotbo_admin::{broadcast_feedback as feedback, broadcast_poll_vote as vote};
use sea_query::OnConflict;

/// The lengths a feedback may have, in UTF-16 units.
const FEEDBACK_LENGTHS: std::ops::RangeInclusive<usize> = 5..=1500;

/// Votes and feedback a member may send, per minute.
static ANSWERS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(20, 60));

/// `POST /updates/{update_id}/vote`: one vote for each member, the last one.
pub async fn vote(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(UpdateInPath { update_id }): Path<UpdateInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    check_pace(&session.user_id)?;
    let db = &engine.db;
    let update = sent_announcement(db, &update_id)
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
        user_id: Set(session.user_id.clone()),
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
    let update = sent_announcement(&engine.db, &update_id)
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
        user_id: Set(session.user_id.clone()),
        content: Set(content.to_string()),
        ..Default::default()
    }
    .insert(&engine.db)
    .await?;
    Ok(Json(json!({ "ok": true })).into_response())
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
