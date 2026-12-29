//! What the page changes, saved by the rules of `guild_ai_features`.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{PATH, show};
use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::written_by,
    staff::answers::sent_form_and_values,
    visit::{member_visit::Visit, opened_page::OpenedPage},
};
use guild_ai_features::{
    choices,
    formulaires::{KeyLimits, KeyModel, ModuleChoice, NewKey},
    keys,
};
use tools::forms::htmx_forms::{check_action, is_from_htmx, refused, saved_form, sent_field};

/// `POST /ai-features/modules`: the key a module uses.
pub async fn choose(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let saved = async {
        let (_, sent) = sent_form_and_values::<ModuleChoice>(&request).await?;
        let [name, choice] =
            ["module", "choice"].map(|name| sent.get(name).and_then(Value::as_str));
        let (name, choice) = (name.unwrap_or_default(), choice.unwrap_or_default());
        choices::choose(&engine, &visit.member, name, choice).await
    }
    .await;
    answer(&engine, &visit, request, saved, true).await
}

/// `POST /ai-features/keys/new`
pub async fn add_key(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = request.form::<NewKey>(NewKey::NAME);
    let key = sent_field(&request, NewKey::KEY);
    let added = keys::add_sent(&engine, &visit.member, sent, key, &request);
    let added = written_by(added).await.map(drop);
    answer(&engine, &visit, request, added, false).await
}

/// `POST /ai-features/keys/{key_id}/{deed}`: its `limits`, its `model`, or `remove`.
pub async fn change_key(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request.get_path("key_id").unwrap_or_default().to_string();
    let member = &visit.member;
    let written = match request.get_path("deed") {
        Some("limits") => {
            let sent = request.form::<KeyLimits>(KeyLimits::NAME);
            let saved = keys::save_limits_sent(&engine, member, &id, sent, &request);
            written_by(saved).await.map(drop)
        }
        Some("model") => {
            let sent = request.form::<KeyModel>(KeyModel::NAME);
            let saved = keys::save_model_sent(&engine, member, &id, sent, &request);
            written_by(saved).await.map(drop)
        }
        Some("remove") => {
            check_action(&request).await?;
            keys::forget(&engine, member, &id).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, true).await
}

/// The page as it is now, or why the change was refused, what was typed staying there.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<(), Failure>,
    keeps_addition: bool,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, "").await);
    }
    let part = show(engine, visit, request, keeps_addition).await?;
    Ok(saved_form(part))
}
