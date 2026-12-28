//! The settings of a tab, and the events.
use runique::{
    axum::extract::rejection::PathRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::not_saved;
use crate::{
    Asked, InPath, Loaded, Tab,
    answer::Overview,
    load, show, tab_in,
    tab_pages::{events, presets},
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::Visit;
use guild_core::access::Own;
use guild_prestige::{
    change_settings, events as event_routes,
    formulaires::{Part, RankingEvent, RankingPreset, RankingSettings},
};
use tools::{
    answers::route_answers::{path_with, read_answer_or_why},
    forms::htmx_forms::{
        check_action, is_from_htmx, refused, saved_form, why_refused, with_failure_message,
    },
    writing::translated_texts::{Texts, number, text, text_with},
};

/// A part of a tab, drawn alone.
#[derive(Serialize)]
pub(super) struct PartOfTab<T> {
    pub(super) shown: T,
    pub(super) address: String,
    pub(super) may_manage: bool,
    pub(super) text: &'static Texts,
}

/// `POST /prestige` and `POST /prestige/{tab}`: the form of the tab.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab_in(in_path);
    let here = tab.address(visit.guild_id());
    if tab == Tab::Events {
        return add_event(&engine, &visit, request).await;
    }
    let loaded = match loaded_with_answer(&engine, &visit, &request, &here).await? {
        Ok(loaded) => loaded,
        Err(answer) => return Ok(answer),
    };
    let part = match tab {
        Tab::Home => None,
        Tab::Gains => Some(RankingSettings::GAINS),
        Tab::Ladder => Some(RankingSettings::LADDER),
        Tab::Announcements => Some(RankingSettings::MESSAGES),
        Tab::Events | Tab::Leaderboard => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked::default();
    let sent = match part {
        None => match preset_in(&request).await {
            Ok(settings) => settings,
            Err(failure) => return Ok(refused(&request, failure, &here).await),
        },
        Some(part) => {
            let form = RankingSettings::sent(&request, &part);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => form.into_form().settings(&part),
                Err(form) => {
                    return show(&engine, &visit, request, tab, &asked, loaded, Some(form)).await;
                }
            }
        }
    };
    let retiered = match &loaded.overview {
        Some(overview) => change(&engine, &visit, overview, sent).await,
        None => Ok(0),
    };
    let retiered = match retiered {
        Ok(retiered) => retiered,
        Err(failure) => return Ok(refused(&request, failure, &here).await),
    };
    let said = (retiered > 0).then(|| {
        let count = number(retiered);
        text_with("prg_saved_retiered", &[("count", &count)])
    });
    show_page_again(&engine, &visit, request, tab, &asked, said).await
}

/// The settings of the preset picked.
async fn preset_in(request: &Page) -> Result<Map<String, Value>, Failure> {
    let form = request.form::<RankingPreset>(RankingPreset::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(presets::settings_of(form.into_form().picked()).unwrap_or_default()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// What the page reads, or its answer when the bot gives none: nothing can then
/// be compared with what is saved.
pub(super) async fn loaded_with_answer(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    here: &str,
) -> Result<Result<Loaded, Response>, Failure> {
    let Some(loaded) = load(engine, visit, &request.headers).await? else {
        return Ok(Err(StatusCode::NOT_FOUND.into_response()));
    };
    if loaded.overview.is_some() {
        return Ok(Ok(loaded));
    }
    let failure = Failure::refused(StatusCode::BAD_GATEWAY, &text("prg_load_error"));
    Ok(Err(refused(request, failure, here).await))
}

/// Saves what `sent` changes; gives how many members it moved to another tier.
pub(super) async fn change(
    engine: &AEngine,
    visit: &Visit,
    overview: &Overview,
    sent: Map<String, Value>,
) -> Result<i64, Failure> {
    let changes = overview.config.changes(sent);
    if changes.is_empty() {
        return Ok(0);
    }
    let answer = change_settings::apply(engine, &visit.member, &Value::Object(changes)).await?;
    Ok(i64::try_from(answer.retiered).unwrap_or(0))
}

/// The page as it is once it is written.
pub(super) async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    asked: &Asked,
    said: Option<String>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&tab.address(visit.guild_id())).into_response());
    }
    let Some(loaded) = load(engine, visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = show(engine, visit, request, tab, asked, loaded, None).await?;
    Ok(match said {
        Some(said) => with_failure_message(part, &said),
        None => saved_form(part),
    })
}

/// A new event. Its window stays open when it is refused, with what it holds.
async fn add_event(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let here = Tab::Events.address(visit.guild_id());
    let form = request.form::<RankingEvent>(RankingEvent::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(_) => return Ok(refused(&request, not_saved(), &here).await),
    };
    let written = |name: &str| form.cleaned::<String>(name);
    let name = written("name").unwrap_or_default();
    let event = json!({
        "type": written("kind"),
        // Without a name, the form gave it its kind.
        "name": events::usual_name(&name).unwrap_or(&name),
        "multiplier": form.cleaned::<f64>("multiplier"),
        "durationMinutes": form.cleaned::<f64>("durationMinutes"),
        "announceChannelId": written("announce_channel_id").filter(|id| !id.is_empty()),
    });
    let added = read_answer_or_why::<Value>(async {
        event_routes::add(visit.engine(), Own(visit.member.clone()), JsonBody(event)).await
    })
    .await;
    if added.is_err() {
        return Ok(refused(&request, not_saved(), &here).await);
    }
    let said = Some(text("prg_event_created"));
    show_page_again(engine, visit, request, Tab::Events, &Asked::default(), said).await
}

/// `POST /prestige/evenements/{event_id}/cancel`.
pub async fn cancel_event(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let event = request.get_path("event_id").unwrap_or_default().to_string();
    let cancelled = read_answer_or_why::<Value>(async {
        event_routes::cancel(
            visit.engine(),
            Own(visit.member.clone()),
            path_with("event_id", &event)?,
        )
        .await
    })
    .await;
    if cancelled.is_err() {
        let here = Tab::Events.address(visit.guild_id());
        return Ok(refused(&request, not_saved(), &here).await);
    }
    let said = Some(text("prg_event_cancelled"));
    show_page_again(
        &engine,
        &visit,
        request,
        Tab::Events,
        &Asked::default(),
        said,
    )
    .await
}

/// The settings of `part`, `None` when they are refused.
pub(super) async fn settings_sent(request: &Page, part: &Part) -> Option<Map<String, Value>> {
    let form = RankingSettings::sent(request, part);
    let form = ValidationForm::try_form(form, request).await.ok()?;
    Some(form.into_form().settings(part))
}
