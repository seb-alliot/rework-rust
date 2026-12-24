//! What the page changes: the channel that receives the announcements, the member's vote
//! and their opinion.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{Asked, PATH, show};
use base::{
    auth::signed_in::SignedIn,
    common::web::{request::JsonBody, response::Failure},
};
use formulaires::updates::{Feedback, NewsChannel, PollAnswer};
use guild_update_channel as update_channel;
use kotbo_updates as updates;
use pages_core::dashboard::{
    communication::answers::written_by,
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{
            is_from_htmx, refused, saying_failed, why_refused, with_failure_message,
        },
        page::{
            member_visit::{OwnVisit, Visit},
            opened_page::OpenedPage,
        },
        writing::translated_texts::text,
    },
};

/// `POST /updates/channel`
pub async fn choose_channel(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<NewsChannel>(NewsChannel::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = json!({ "channelId": form.into_form().channel_id() });
            let member = visit.member.clone();
            written_by(update_channel::save_channel(
                visit.engine(),
                member,
                JsonBody(sent),
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    let is_old_kept = match written {
        Ok(answer) => answer["oldFollowKept"] == true,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_old_kept {
        return answer(&engine, &visit, request, Ok("upd_channel_saved")).await;
    }
    let said = text("upd_channel_old_kept");
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let page = show(&engine, &visit, request, &opened.asked()).await?;
    Ok(saying_failed(page, &said))
}

/// `POST /updates/{update_id}/vote`
pub async fn vote(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<PollAnswer>(PollAnswer::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = json!({
                "optionIndex": form.into_form().option(),
                "guildId": visit.guild_id(),
            });
            let member = SignedIn(visit.member.session.clone());
            let update = path_with("update_id", update_of(&request))?;
            written_by(updates::vote(
                visit.engine(),
                member,
                update,
                JsonBody(sent),
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| "upd_poll_saved");
    answer(&engine, &visit, request, written).await
}

/// `POST /updates/{update_id}/feedback`
pub async fn leave_feedback(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<Feedback>(Feedback::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = json!({
                "content": form.into_form().content(),
                "guildId": visit.guild_id(),
            });
            let member = SignedIn(visit.member.session.clone());
            let update = path_with("update_id", update_of(&request))?;
            written_by(updates::leave_feedback(
                visit.engine(),
                member,
                update,
                JsonBody(sent),
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| "upd_feedback_sent");
    answer(&engine, &visit, request, written).await
}

fn update_of(request: &Page) -> &str {
    request.get_path("update_id").unwrap_or_default()
}

/// The page once written, which says it; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<&str, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let said = match written {
        Ok(said) => text(said),
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let page = show(engine, visit, request, &opened.asked::<Asked>()).await?;
    Ok(with_failure_message(page, &said))
}
