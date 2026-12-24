//! What the page changes. The bot works out the boards and its messages on Discord;
//! only a tournament nobody sees yet is created and removed here.
use chrono::NaiveDateTime;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Asked, PATH, Tab, detail_of, hand_layout, is_id,
    sheet::{copy_of, has_no_draw},
    show,
};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::tournaments::{
        EntrantChange, LobbyPlaces, MatchSchedule, PastedNames, StartChoice, StudioDetails,
    },
    guild::{access::Own, tournaments::drafts},
    pages::dashboard::{
        community::bot_deeds::{ask_bot, refused_by},
        shared::{
            htmx_forms::{
                check_action, check_token, is_from_htmx, moved_to, refused, saying, saying_failed,
                why_refused,
            },
            member_visit::{OwnVisit, Visit},
            opened_page::OpenedPage,
            page_links::link_to,
            route_answers::{path_with, read_answer_or_why},
            translated_texts::text,
        },
        staff::planning::clock::Clock,
    },
};

/// `POST /tournaments/add`
pub async fn add(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match studio_in(&engine, &visit, &request).await? {
        Ok(tournament) => create(&visit, tournament).await,
        Err(failure) => Err(failure),
    };
    let said = "api_ok_tournament_create";
    answer(&engine, &visit, request, written, said, Asked::default()).await
}

/// `POST /tournaments/{tournament_id}/save`
pub async fn save(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = id_in(&request)?;
    let written = match studio_in(&engine, &visit, &request).await? {
        Ok(changes) => ask_bot(&visit, Method::PATCH, &one(&id), &changes).await,
        Err(failure) => Err(failure),
    };
    let said = "api_ok_tournament_update";
    answer(&engine, &visit, request, written, said, Asked::sheet(id)).await
}

/// `POST /tournaments/{tournament_id}/copy`: the copy is opened.
pub async fn copy(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = id_in(&request)?;
    let written = match detail_of(&visit, &id).await {
        Some(detail) => create(&visit, copy_of(&detail.tournament)).await,
        None => Err(unreadable()),
    };
    let copy = written.as_ref().ok().and_then(|copy| copy["id"].as_str());
    let opened = copy.map_or_else(Asked::default, |copy| Asked::sheet(copy.to_string()));
    let said = "api_ok_tournament_duplicate";
    answer(&engine, &visit, request, written, said, opened).await
}

/// `POST /tournaments/{tournament_id}/start`
pub async fn start(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = id_in(&request)?;
    let form = request.form::<StartChoice>(StartChoice::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let seeding = match form.seeding() {
                // Nothing is left to draw.
                "live" if is_laid_out(&visit, &id).await => "order",
                seeding => seeding,
            };
            let path = format!("{}/start", one(&id));
            ask_bot(&visit, Method::POST, &path, &json!({ "seeding": seeding })).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer_here(&engine, &visit, request, written, "api_ok_tournament_start").await
}

async fn is_laid_out(visit: &Visit, id: &str) -> bool {
    let detail = detail_of(visit, id).await;
    detail.is_some_and(|detail| has_no_draw(&detail.tournament))
}

/// `POST /tournaments/{tournament_id}/{deed}`: `publish`, `reopen`, `cancel` or
/// `delete`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = id_in(&request)?;
    let (deed, said) = match request.get_path("deed") {
        Some("publish") => ("publish", "api_ok_tournament_publish"),
        Some("reopen") => ("reopen", "api_ok_tournament_reopen"),
        Some("cancel") => ("cancel", "api_ok_tournament_cancel"),
        Some("delete") => {
            let written = remove(&visit, &id).await;
            let said = "api_ok_tournament_delete";
            return answer(&engine, &visit, request, written, said, Asked::default()).await;
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let path = format!("{}/{deed}", one(&id));
    let written = ask_bot(&visit, Method::POST, &path, &json!({})).await;
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/layout/{phase}`: the matches picked by hand.
pub async fn lay_out(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let written = save_layout(&visit, &request, false).await?;
    let said = "api_ok_tournament_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/layout/{phase}/reset`: back to the automatic
/// order.
pub async fn reset_layout(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let written = save_layout(&visit, &request, true).await?;
    let said = "api_ok_tournament_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// The bot takes every phase at once.
async fn save_layout(
    visit: &Visit,
    request: &Page,
    is_automatic: bool,
) -> Result<Result<Value, Failure>, Failure> {
    let id = id_in(request)?;
    let Some(detail) = detail_of(visit, &id).await else {
        return Ok(Err(unreadable()));
    };
    let index = request.get_path_as::<usize>("phase").unwrap_or(usize::MAX);
    let mut phases = detail.tournament.phases;
    let (Some(phase), Some(view)) = (phases.get_mut(index), detail.board.phases.get(index)) else {
        return Err(not_found());
    };
    phase.layout = if is_automatic {
        None
    } else {
        let sent = request.prisme.checked_data();
        let room_of = |field: &str| sent?.get(field)?.parse().ok();
        match hand_layout::picked(view, room_of) {
            Ok(layout) => Some(layout),
            Err(why) => return Ok(Err(Failure::refused(StatusCode::BAD_REQUEST, &why))),
        }
    };
    Ok(ask_bot(
        visit,
        Method::PATCH,
        &one(&id),
        &json!({ "phases": phases }),
    )
    .await)
}

/// `POST /tournaments/{tournament_id}/entrants/add`: a member or a name.
pub async fn add_entrant(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("{}/entrants", one(&id_in(&request)?));
    let written = send_entrant(&visit, &request, Method::POST, &path).await;
    let said = "api_ok_tournament_entrant_add";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/paste`: several names.
pub async fn paste_entrants(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("{}/entrants/bulk", one(&id_in(&request)?));
    let form = request.form::<PastedNames>(PastedNames::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => ask_bot(&visit, Method::POST, &path, &form.into_form().body()).await,
        Err(form) => Err(why_refused(form.forms())),
    };
    let said = "api_ok_tournament_entrants_added";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/order`: the rows are already moved in the
/// page. Refused, it is drawn again as it was.
pub async fn order_entrants(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let sent = request.prisme.checked_data();
    let ids = sent.and_then(|sent| sent.get("entrantIds"));
    let ids: Vec<_> = ids
        .into_iter()
        .flat_map(|ids| ids.split(','))
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .collect();
    let path = format!("{}/entrants/order", one(&id_in(&request)?));
    let sent = json!({ "entrantIds": ids });
    let Err(failure) = ask_bot(&visit, Method::PUT, &path, &sent).await else {
        if is_from_htmx(&request.headers) {
            return Ok(StatusCode::NO_CONTENT.into_response());
        }
        let opened = OpenedPage::of(&visit, &request, PATH);
        return Ok(opened.again(&request, "").await);
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    let why = match &failure {
        Failure::Refused(_, said) => said["error"].as_str().map(str::to_string),
        _ => None,
    };
    let Some(why) = why.filter(|_| is_from_htmx(&request.headers)) else {
        return Ok(refused(&request, failure, &opened.address()).await);
    };
    let mut page = show(&engine, &visit, request, opened.asked()).await?;
    // The form targets itself, for a move to dim nothing.
    let whole_page = HeaderValue::from_static("#tournaments");
    page.headers_mut().insert("hx-retarget", whole_page);
    Ok(saying_failed(page, &why))
}

/// `POST /tournaments/{tournament_id}/entrants/waiting/{user_id}`: lets in one who
/// waits.
pub async fn admit(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("{}/entrants", one(&id_in(&request)?));
    let sent = json!({ "userId": request.get_path("user_id") });
    let written = ask_bot(&visit, Method::POST, &path, &sent).await;
    let said = "api_ok_tournament_entrant_add";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/{entrant_id}/change`: another name, or
/// someone else in their place.
pub async fn change_entrant(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = entrant_in(&request)?;
    let written = send_entrant(&visit, &request, Method::PATCH, &path).await;
    let said = "api_ok_tournament_entrant_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/{entrant_id}/{deed}`: `withdraw`,
/// `reinstate` or `remove`.
pub async fn settle_entrant(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = entrant_in(&request)?;
    let (method, path, sent, said) = match request.get_path("deed") {
        Some("withdraw") => (
            Method::PUT,
            format!("{path}/withdrawn"),
            json!({ "withdrawn": true }),
            "api_ok_tournament_withdrawn",
        ),
        Some("reinstate") => (
            Method::PUT,
            format!("{path}/withdrawn"),
            json!({ "withdrawn": false }),
            "api_ok_tournament_reinstated",
        ),
        Some("remove") => (
            Method::DELETE,
            path,
            json!({}),
            "api_ok_tournament_entrant_remove",
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_bot(&visit, method, &path, &sent).await;
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/{entrant_id}/players/add`
pub async fn add_player(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("{}/members", entrant_in(&request)?);
    let written = send_entrant(&visit, &request, Method::POST, &path).await;
    let said = "api_ok_tournament_entrant_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/entrants/{entrant_id}/players/{user_id}/remove`
pub async fn remove_player(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let player = named(&request, "user_id");
    let path = format!("{}/members/{player}", entrant_in(&request)?);
    let written = ask_bot(&visit, Method::DELETE, &path, &json!({})).await;
    let said = "api_ok_tournament_entrant_update";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/results/{phase}/{stage}/{round}/{position}/{deed}`:
/// `score` for a duel, `places` for a lobby, `clear`.
pub async fn enter_result(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("{}/results/{}", one(&id_in(&request)?), match_in(&request));
    let deed = request.get_path("deed").unwrap_or_default();
    let mut said = "api_ok_tournament_result";
    let written = match deed {
        "score" => {
            check_action(&request).await?;
            let sent = request.prisme.checked_data();
            let score = sent.and_then(|sent| sent.get("score"));
            let scores: Vec<i64> = score
                .into_iter()
                .flat_map(|score| score.split('-'))
                .filter_map(|sets| sets.trim().parse().ok())
                .collect();
            ask_bot(&visit, Method::PUT, &path, &json!({ "scores": scores })).await
        }
        "places" => {
            let form = request.form::<LobbyPlaces>(LobbyPlaces::NAME);
            match ValidationForm::try_form(form, &request).await {
                Ok(form) => ask_bot(&visit, Method::PUT, &path, &form.into_form().body()).await,
                Err(form) => Err(why_refused(form.forms())),
            }
        }
        "clear" => {
            check_action(&request).await?;
            said = "api_ok_tournament_result_cleared";
            ask_bot(&visit, Method::DELETE, &path, &json!({})).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/schedule/{phase}/{stage}/{round}/{position}`
pub async fn schedule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("{}/schedule/{}", one(&id_in(&request)?), match_in(&request));
    let form = request.form::<MatchSchedule>(MatchSchedule::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let at = instant_of(&engine, &visit, form.starts_at()).await?;
            ask_bot(&visit, Method::PUT, &path, &form.body(at)).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let said = "api_ok_tournament_schedule";
    answer_here(&engine, &visit, request, written, said).await
}

/// `POST /tournaments/{tournament_id}/history/{change_id}/undo`
pub async fn undo(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let change = named(&request, "change_id");
    let path = format!("{}/history/{change}/undo", one(&id_in(&request)?));
    let written = ask_bot(&visit, Method::POST, &path, &json!({})).await;
    answer_here(&engine, &visit, request, written, "api_ok_tournament_undo").await
}

/// What the studio sends; or why its form is refused.
async fn studio_in(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
) -> Result<Result<Value, Failure>, Failure> {
    let form = request.form::<StudioDetails>(StudioDetails::NAME);
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(Err(why_refused(form.forms()))),
    };
    let Some(sent) = request.prisme.checked_data() else {
        check_token(request)?;
        return Ok(Err(unreadable()));
    };
    let at = instant_of(engine, visit, form.scheduled_at()).await?;
    Ok(Ok(form.body(sent, at)))
}

/// A time written on the clock of the server.
async fn instant_of(
    engine: &AEngine,
    visit: &Visit,
    written: Option<NaiveDateTime>,
) -> Result<Option<DateTime<Utc>>, Failure> {
    let Some(written) = written else {
        return Ok(None);
    };
    let clock = Clock {
        zone: visit.timezone(engine).await?,
        now: Utc::now(),
    };
    Ok(Some(clock.instant(written)))
}

async fn create(visit: &Visit, tournament: Value) -> Result<Value, Failure> {
    let member = Own(visit.member.clone());
    let created = drafts::create(visit.engine(), member, JsonBody(tournament));
    read_answer_or_why::<Value>(created)
        .await
        .map_err(refused_by)
}

async fn remove(visit: &Visit, id: &str) -> Result<Value, Failure> {
    read_answer_or_why::<Value>(async {
        let named = path_with("tournament_id", id)?;
        let sent = visit.request_with(Method::DELETE, &one(id), &json!({}));
        drafts::remove(visit.engine(), Own(visit.member.clone()), named, sent).await
    })
    .await
    .map_err(refused_by)
}

async fn send_entrant(
    visit: &Visit,
    request: &Page,
    method: Method,
    path: &str,
) -> Result<Value, Failure> {
    let form = request.form::<EntrantChange>(EntrantChange::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => ask_bot(visit, method, path, &form.into_form().body()).await,
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// Where the bot takes what changes a tournament.
fn one(id: &str) -> String {
    format!("{PATH}/{id}")
}

fn id_in(request: &Page) -> Result<String, Failure> {
    let id = request.get_path("tournament_id").filter(|id| is_id(id));
    id.map(str::to_string).ok_or_else(not_found)
}

fn named(request: &Page, name: &str) -> String {
    urlencoding::encode(request.get_path(name).unwrap_or_default()).into_owned()
}

fn entrant_in(request: &Page) -> Result<String, Failure> {
    let entrant = named(request, "entrant_id");
    Ok(format!("{}/entrants/{entrant}", one(&id_in(request)?)))
}

fn match_in(request: &Page) -> String {
    ["phase", "stage", "round", "position"]
        .map(|name| named(request, name))
        .join("/")
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &text("save_failed"))
}

fn unreadable() -> Failure {
    Failure::refused(StatusCode::BAD_GATEWAY, &text("sea_load_error"))
}

impl Asked {
    /// The sheet of a tournament, on its first tab.
    fn sheet(id: String) -> Self {
        Self {
            t: Some(id),
            ..Self::default()
        }
    }

    /// Where the page is, without its dialogs.
    fn address(&self, guild_id: &str) -> String {
        let mut address = link_to(guild_id, PATH);
        if let Some(id) = &self.t {
            address.push_str(&format!("?t={}", urlencoding::encode(id)));
            if self.tab != Tab::Board {
                address.push_str(&format!("&tab={}", self.tab.id()));
            }
            if self.phase > 0 {
                address.push_str(&format!("&phase={}", self.phase));
            }
        }
        address
    }
}

/// The same tab, its dialog closed.
async fn answer_here(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let opened = Asked {
        played: None,
        layout: None,
        ..OpenedPage::of(visit, &request, PATH).asked()
    };
    answer(engine, visit, request, written, said, opened).await
}

/// The page as `opened` asks it, which says `said`; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
    opened: Asked,
) -> Result<Response, Failure> {
    if let Err(failure) = written {
        let back = OpenedPage::of(visit, &request, PATH).address();
        return Ok(refused(&request, failure, &back).await);
    }
    let said = text(said);
    let address = opened.address(visit.guild_id());
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said.as_str());
        return Ok(Redirect::to(&address).into_response());
    }
    let page = show(engine, visit, request, opened).await?;
    Ok(moved_to(saying(page, &said), &address))
}
