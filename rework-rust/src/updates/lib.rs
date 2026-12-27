//! `/api/dashboard/updates`: Kotbo's announcements, open to every signed-in
//! member, with their polls and the feedback they ask for.
mod announcement;
mod answers_of_members;
mod routes;

use runique::{
    prelude::{serde_json::json, *},
    translation::{current_lang, t},
    utils::aliases::ADb,
};

use announcement::{English, Poll, Sent, count_votes};
use base_auth::signed_in::SignedIn;
use base_discord::server_content::emojis::Emojis;
use base_web::response::Failure;
use entities_kotbo_admin::{
    broadcast_feedback as feedback, broadcast_log, broadcast_poll_vote as vote,
};

pub use announcement::Update;
pub use answers_of_members::{leave_feedback, vote};
pub use routes::routes;

/// The status of an announcement that went out.
const SENT: &str = "SENT";

const MOST_UPDATES: u64 = 30;

/// Where an answer comes from when no server is known.
const DASHBOARD: &str = "dashboard";

pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let updates = latest(&engine.db, &session.user_id).await?;
    let emojis = Emojis::of_discord().await;
    let updates: Vec<_> = updates.iter().map(|update| update.shown(&emojis)).collect();
    Ok(Json(json!({ "updates": updates })).into_response())
}

/// The latest announcements as the member `user_id` sees them, in their language.
pub async fn latest(db: &ADb, user_id: &str) -> Result<Vec<Update>, DbErr> {
    let updates = search!(broadcast_log::Entity => Status eq SENT, desc CreatedAt)
        .limit(MOST_UPDATES)
        .into_select()
        .into_partial_model::<Sent>()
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

#[derive(Deserialize)]
pub struct UpdateInPath {
    update_id: String,
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
