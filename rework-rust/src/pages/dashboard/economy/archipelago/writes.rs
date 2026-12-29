//! What the page changes. The bot closes the sea: it paints the souvenir it announces.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    success,
};

use super::{ArchipelagoPage, CLOSING, MODULE, PATH, SEA, chart::Chart, manages, read_overview};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::from_bot,
    community::bot_deeds::done_by,
    layout::page_frame,
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use guild_core::access::Own;
use guild_economy::archipelago::settings;
use tools::{
    answers::refusal_texts::refusal_text,
    forms::htmx_forms::{
        check_token, is_from_htmx, refused, saved_form, saying_failed, sent_field,
    },
    page::page_links::link_to,
    writing::translated_texts::text,
};

/// `POST /archipelago/settings`: the size of the next seas and the channel of the
/// announcements. What is asked before the sea is closed names that channel.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let channel = sent_field(&request, "channel");
    let body = json!({
        "seaSize": sent_field(&request, "size"),
        "announceChannelId": Some(channel).filter(|id| !id.is_empty()),
    });
    let member = Own(visit.member.clone());
    let saved = done_by(settings::change(visit.engine(), member, JsonBody(body))).await;
    if let Err(failure) = saved {
        let back = link_to(visit.guild_id(), PATH);
        return Ok(refused(&request, failure, &back).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(opened_again(&visit, &request, "arcp_saved").await);
    }
    Ok(saved_form(
        drawn_again(&engine, &visit, request, CLOSING).await?,
    ))
}

/// `POST /archipelago/close`: the `number` is that of the sea on the screen, for another
/// one opened meanwhile to stay open. The sea is read again even when it is refused.
pub async fn close_sea(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let number = sent_field(&request, "number").parse::<i64>().ok();
    let path = format!("{PATH}/close");
    let closed = visit
        .send_to_bot(Method::POST, &path, &json!({ "number": number }))
        .await;
    let is_part = is_from_htmx(&request.headers);
    match closed {
        Ok(_) if is_part => Ok(saved_form(
            drawn_again(&engine, &visit, request, SEA).await?,
        )),
        Ok(_) => Ok(opened_again(&visit, &request, "arcp_close_done").await),
        Err(refusal) if is_part => {
            let why = refusal_text(refusal);
            Ok(saying_failed(
                drawn_again(&engine, &visit, request, SEA).await?,
                &why,
            ))
        }
        Err(refusal) => {
            let back = link_to(visit.guild_id(), PATH);
            Ok(refused(&request, from_bot(refusal), &back).await)
        }
    }
}

async fn opened_again(visit: &Visit, request: &Page, said: &str) -> Response {
    success!(request.notices => text(said));
    Redirect::to(&link_to(visit.guild_id(), PATH)).into_response()
}

/// The part `template`, as the sea is now. The page keeps its own when it can't be read.
async fn drawn_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    template: &str,
) -> Result<Response, Failure> {
    let (state, answer, chart, zone) = tokio::join!(
        page_frame::load_state(engine, &visit.member),
        read_overview(visit),
        async {
            match template {
                SEA => Some(Chart::ask(visit, true).await),
                _ => None,
            }
        },
        visit.timezone(engine),
    );
    let Some(state) = state? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if answer.is_none() {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let may_manage = state.may_configure(MODULE) || manages(visit);
    let mut page = ArchipelagoPage::of(visit, &state, answer, Vec::new(), &zone?);
    page.may_manage = may_manage;
    page.chart = chart.map(|chart| chart.liftable(may_manage));
    page.is_part = true;
    Ok(render_page(request, template, None, MODULE, &page))
}
