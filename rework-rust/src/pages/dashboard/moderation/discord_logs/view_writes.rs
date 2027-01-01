//! The views the member keeps, and how much they want to see at once.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    success,
};

use super::{
    feed::{
        PATH,
        address::Asked,
        desk::{Desk, EXPAND_COOKIE},
        saved_views::{changes, new_view},
    },
    show_part,
};
use base_auth::cookies::build_cookie;
use base_web::{
    request::InAddress,
    response::{Failure, set_cookies},
};
use dashboard_frame::{
    staff::answers::sent_form_and_values,
    visit::member_visit::{OwnVisit, Visit},
};
use form_shared::settings_parts::CheckedFields;
use guild_core::features::sections::Sections;
use guild_discord_logs::{
    formulaires::{KeptView, LogExpansion},
    journal::saved_views,
};
use tools::{
    forms::htmx_forms::{check_token, is_from_htmx, moved_to, refused, saved_form, telling_script},
    page::page_links::link_to,
    writing::translated_texts::text_with,
};

const YEAR_IN_SECONDS: u32 = 365 * 24 * 60 * 60;

/// `POST /logs/views`: keeps what the address shows under a name.
pub async fn keep_view(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (form, _) = sent_form_and_values::<KeptView>(&request).await?;
    Sections::to_see(&engine.db, &visit.member, "logs").await?;
    let asked: Asked = request.query().unwrap_or_default();
    let Some((_, desk)) = Desk::open(&engine, &visit, &request).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let mut address = asked.address(None);
    let view = new_view(
        &address.view,
        &form.text_of("name"),
        &form.text_of("visibility"),
        form.is_on("keep_day"),
        &desk.clock,
    );
    let kept = match saved_views::create(desk.db, &visit.member, view).await {
        Ok(kept) => kept,
        Err(failure) => return Ok(refuse(&visit, &request, &address, failure).await),
    };
    // A view kept without its day shows its whole period.
    address.view.day = kept.day;
    address.kept_id = kept.id;
    let page = address.to(visit.guild_id(), PATH, &[]);
    let said = text_with("lgj_view_saved", &[("name", &kept.name)]);
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        return Ok(Redirect::to(&page).into_response());
    }
    let feed = desk.feed(address, "").await?;
    let shown = moved_to(show_part(request, "feed", feed), &page);
    Ok(telling_script(
        shown,
        Some(&said),
        "kotbo:saved",
        &json!({}),
    ))
}

/// `POST /logs/views/{view_id}`: the view takes what the address shows.
pub async fn update_view(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    Sections::to_see(&engine.db, &visit.member, "logs").await?;
    let asked: Asked = request.query().unwrap_or_default();
    let id = request.part("view_id").to_string();
    let Some((_, desk)) = Desk::open(&engine, &visit, &request).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let address = asked.address(None);
    let changes = changes(&address.view, &desk.clock);
    let updated = saved_views::update(desk.db, &visit.member, &id, changes).await;
    let kept = match updated {
        Ok(kept) => kept,
        Err(failure) => return Ok(refuse(&visit, &request, &address, failure).await),
    };
    let page = address.to(visit.guild_id(), PATH, &[]);
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text_with("lgj_view_updated", &[("name", &kept.name)]));
        return Ok(Redirect::to(&page).into_response());
    }
    let feed = desk.feed(address, "").await?;
    Ok(saved_form(show_part(request, "feed", feed)))
}

async fn refuse(
    visit: &Visit,
    request: &Page,
    address: &super::feed::address::Address,
    failure: Failure,
) -> Response {
    let back = address.to(visit.guild_id(), PATH, &[]);
    refused(request, failure, &back).await
}

/// `POST /logs/expand`: whether this browser always unfolds everything.
pub async fn pick_expansion(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let (form, _) = sent_form_and_values::<LogExpansion>(&request).await?;
    let is_on = form.is_on("expand");
    let mut answer = if is_from_htmx(&request.headers) {
        StatusCode::NO_CONTENT.into_response()
    } else {
        Redirect::to(&link_to(visit.guild_id(), PATH)).into_response()
    };
    let cookie = build_cookie(
        EXPAND_COOKIE,
        if is_on { "1" } else { "0" },
        YEAR_IN_SECONDS,
    );
    set_cookies(&mut answer, &[cookie]);
    Ok(answer)
}
