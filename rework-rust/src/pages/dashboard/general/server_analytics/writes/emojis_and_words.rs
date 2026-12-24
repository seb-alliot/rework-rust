//! The emojis refused, and the count of the words and the members.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{from_str, json},
        *,
    },
};

use super::{Said, answer, named, own_address};
use base::common::web::{request::JsonBody, response::Failure};
use form_shared::settings_parts::field_text;
use guild_automod::{
    emoji_bans,
    formulaires::{EmojiBan, Picked},
};
use pages_core::dashboard::{
    communication::answers::{ask_bot, written_by},
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{check_action, why_refused},
        page::member_visit::OwnVisit,
    },
};

/// `POST /analytics/words/enable`
pub async fn enable_words(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let sent = json!({ "wordStatsEnabled": true });
            ask_bot(&visit, Method::PATCH, "/channels-management", &sent).await
        }
        Err(failure) => Err(failure),
    };
    let written = written.map(|_| Said::done("an_adv_words_enabled_toast"));
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/members/rescan`
pub async fn count_members_again(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let sent = json!({ "force": false });
            ask_bot(&visit, Method::POST, "/analytics/rescan-members", &sent).await
        }
        Err(failure) => Err(failure),
    };
    let written = written.map(|_| Said::done("an_mem_sync_started"));
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/emoji-bans/add`: an emoji or a sticker of the rankings, deleted from
/// now on.
pub async fn ban_emoji(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<EmojiBan>(EmojiBan::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            match from_str::<Picked>(field_text(form.forms(), EmojiBan::PICKED)) {
                Ok(picked) => {
                    let rule = json!({
                        "kind": picked.kind,
                        "key": picked.key,
                        "name": picked.name,
                        "iconUrl": picked.icon_url,
                        "action": "DELETE",
                    });
                    written_by(emoji_bans::add(
                        visit.engine(),
                        own_address(&visit),
                        JsonBody(rule),
                    ))
                    .await
                }
                Err(_) => return Ok(StatusCode::BAD_REQUEST.into_response()),
            }
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// `POST /analytics/emoji-bans/{id}/delete`
pub async fn allow_emoji(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let rule = path_with("id", named(&request, "id"))?;
            written_by(emoji_bans::remove(
                visit.engine(),
                own_address(&visit),
                rule,
            ))
            .await
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}
