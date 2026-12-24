//! What the page changes: its form, a line of the items in it, and the module put
//! back on, which is up to the bot.
use runique::{
    axum::{body::Body, http},
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{Asked, MODULE, PART, catalogue, kind_form::Picked, load, rules};
use base::{
    bot::relay::Refusal,
    common::web::{request::JsonBody, response::Failure},
};
use guild_core::{access::Own, modules::switch};
use guild_drops::{
    formulaires::{DropsEditor, KINDS, MOST_ITEMS, SHARED_PART, item_field},
    settings_changes,
};
use pages_core::dashboard::shared::{
    answers::{
        refusal_texts,
        route_answers::{path_with, read_answer_or_why},
    },
    forms::htmx_forms::{check_action, is_from_htmx, refused, saved_form, why_refused},
    page::member_visit::{Visit, render_page},
};

/// An item just picked, with its share.
const SHARE: &str = "pages/dashboard/leveling/_drop_share.html";

/// `POST /drops`: the parts that were edited, one after the other.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<DropsEditor>(DropsEditor::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let here = Asked::default().address(visit.guild_id());
            return Ok(refused(&request, why_refused(form.forms()), &here).await);
        }
    };
    let asked = Asked {
        history: form.shown_history(),
        ..Asked::default()
    };
    let here = asked.address(visit.guild_id());
    // What was typed stays in the page when a part is refused.
    if form.is_edited(SHARED_PART)
        && let Err(refusal) = change_shared(&visit, form.shared_settings()).await
    {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    for kind in KINDS {
        if !form.is_edited(kind) {
            continue;
        }
        if let Err(refusal) = change_kind(&visit, kind, form.settings_of(kind)).await {
            return Ok(refused(&request, told(refusal), &here).await);
        }
    }
    show_page_again(&engine, &visit, request, &asked).await
}

/// `PUT /drops`.
async fn change_shared(visit: &Visit, sent: Map<String, Value>) -> Result<(), Refusal> {
    read_answer_or_why::<Value>(async {
        let mut request = http::Request::new(Body::from(Value::Object(sent).to_string()));
        *request.method_mut() = Method::PUT;
        let json = HeaderValue::from_static("application/json");
        request
            .headers_mut()
            .insert(http::header::CONTENT_TYPE, json);
        settings_changes::save_settings(visit.engine(), Own(visit.member.clone()), request).await
    })
    .await
    .map(|_| ())
}

/// `PUT /drops/{kind}`.
async fn change_kind(visit: &Visit, kind: &str, sent: Value) -> Result<(), Refusal> {
    read_answer_or_why::<Value>(async {
        let own = Own(visit.member.clone());
        let kind = path_with("kind", kind)?;
        settings_changes::write_kind(visit.engine(), own, kind, JsonBody(sent)).await
    })
    .await
    .map(|_| ())
}

/// `GET /drops/items/{item_id}`: one more item that may fall. The lines the form has
/// are sent along: the new one takes the first number left, and what is missing to
/// reach a hundred.
pub async fn new_item(
    Query(written): Query<StrMap>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let items = catalogue(&visit).await;
    let id = request.get_path("item_id").unwrap_or_default();
    let Some(item) = items.iter().find(|item| item.id == id) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let at_line = |at: usize, part: &str| written.get(&item_field(at, part));
    let is_picked = (0..MOST_ITEMS).any(|at| at_line(at, "id").is_some_and(|other| other == id));
    let free = (0..MOST_ITEMS).find(|at| at_line(*at, "id").is_none());
    let (Some(at), false) = (free, is_picked) else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let shared_out = (0..MOST_ITEMS)
        .filter_map(|at| at_line(at, "weight")?.trim().parse::<i64>().ok())
        .fold(0, i64::saturating_add);
    let left = rules::ITEM_WEIGHT_TOTAL.saturating_sub(shared_out);
    let weight = Ord::clamp(left, rules::ITEM_WEIGHT.min, rules::ITEM_WEIGHT.max);
    let share = Picked::of(at, id, Some(item), weight);
    Ok(render_page(request, SHARE, None, "share", &share))
}

/// `POST /drops/module/resume`: the module is on, but its own switch says otherwise.
/// The bot puts it right.
pub async fn resume(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = Asked {
        history: request.get_query("history").map(str::to_string),
        ..Asked::default()
    };
    let path = format!("/modules/{MODULE}");
    let body = json!({ "status": "active" });
    let answer = match visit.send_to_bot(Method::PUT, &path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => {
            let here = asked.address(visit.guild_id());
            return Ok(refused(&request, told(refusal), &here).await);
        }
    };
    switch::record_answer(&engine, &visit.member, answer).await?;
    show_page_again(&engine, &visit, request, &asked).await
}

/// The part of the page for htmx, else the page.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&asked.address(visit.guild_id())).into_response());
    }
    let Some((_, page)) = load(engine, visit, asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(saved_form(render_page(request, PART, None, "drops", &page)))
}

fn told(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
}
