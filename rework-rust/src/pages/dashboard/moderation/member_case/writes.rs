//! What is written from the file of a member. The page is drawn again as it was;
//! the window over another page reads its file again by itself (`member_case.js`).
use runique::{
    axum::http::Uri,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, Tab, show};
use crate::{
    common::{format::is_discord_id, request::JsonBody, response::Failure},
    formulaires::{
        members::{LinkedAccount, MemberAction, ModeratorNote},
        reputation::PointsAdjustment,
    },
    guild::{
        access::Own,
        members::{double_accounts, moderator_note},
        moderation::report_changes,
    },
    pages::dashboard::{
        moderation::answers::from_bot,
        security::sanctions,
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, leaving_for, moved_to, refused, saying, saying_partly,
                why_refused,
            },
            member_visit::{OwnVisit, Visit},
            page_links::link_to,
            route_answers::{path_of, path_with, query_in, read_answer_or_why},
            translated_texts::{text, text_with},
        },
    },
};

/// The id of what is drawn again: `_member_case_content.html`.
const ROOT: &str = "member-case";

/// The file a write comes from, and the tab it was open at.
struct Place {
    id: String,
    /// `/dashboard/{guild_id}/members/{user_id}/case`
    here: String,
    tab: Option<String>,
    /// What the tab was asked, without its `?`.
    query: String,
}

enum Said {
    /// The page shows it.
    Nothing,
    Done(String),
    Partly(String),
}

impl Place {
    /// `None` when the address names nobody.
    fn of(visit: &Visit, request: &Page) -> Option<Self> {
        let id = request.get_path("user_id").filter(|id| is_discord_id(id))?;
        let here = link_to(visit.guild_id(), &format!("{PATH}/{id}/case"));
        // The filters change the address, not the forms around them.
        let opened = opened_address(request);
        let tab = opened
            .as_ref()
            .and_then(|address| address.path().strip_prefix(&here))
            .and_then(|rest| rest.strip_prefix('/'));
        Some(Self {
            id: id.to_string(),
            tab: tab.filter(|tab| !tab.is_empty()).map(str::to_string),
            query: tab
                .and(opened.as_ref())
                .and_then(Uri::query)
                .unwrap_or_default()
                .to_string(),
            here,
        })
    }

    fn address(&self) -> String {
        let mut address = self.here.clone();
        if let Some(tab) = &self.tab {
            address.push_str(&format!("/{tab}"));
        }
        if !self.query.is_empty() {
            address.push_str(&format!("?{}", self.query));
        }
        address
    }
}

/// htmx says the address the browser shows, the browser the one of the page.
fn opened_address(request: &Page) -> Option<Uri> {
    ["hx-current-url", "referer"].iter().find_map(|name| {
        let address = request.headers.get(*name)?.to_str().ok()?;
        address.parse::<Uri>().ok()
    })
}

/// The file of a member a form of another page was sent from, as those of the staff.
pub struct OpenedCase {
    id: String,
    tab: Option<String>,
    query: String,
    address: String,
}

impl OpenedCase {
    /// `None` when it was sent from elsewhere.
    pub fn of(visit: &Visit, request: &Page) -> Option<Self> {
        let opened = opened_address(request)?;
        let members = format!("{}/", link_to(visit.guild_id(), PATH));
        let mut rest = opened.path().strip_prefix(&members)?.split('/');
        let id = rest.next().filter(|id| is_discord_id(id))?;
        if rest.next() != Some("case") {
            return None;
        }
        Some(Self {
            id: id.to_string(),
            tab: rest.next().map(str::to_string),
            query: opened.query().unwrap_or_default().to_string(),
            address: opened
                .path_and_query()
                .map(ToString::to_string)
                .unwrap_or_default(),
        })
    }

    pub fn address(&self) -> String {
        self.address.clone()
    }

    /// Whether the tab of the staff is open.
    pub fn is_staff(&self) -> bool {
        self.tab.as_deref() == Some(Tab::Staff.id())
    }

    /// The file as it is now.
    pub async fn drawn(
        self,
        engine: &AEngine,
        visit: &Visit,
        request: Page,
    ) -> Result<Response, Failure> {
        let Query(asked) = query_in::<Asked>(&format!("/?{}", self.query))?;
        show(engine, visit, request, self.id, self.tab, asked).await
    }
}

fn unknown() -> Response {
    StatusCode::NOT_FOUND.into_response()
}

/// `POST /members/{user_id}/case/actions`
pub async fn moderate(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let form = request.form::<MemberAction>(MemberAction::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Err(form) => Err(why_refused(form.forms())),
        Ok(form) => {
            let form = form.into_form();
            let kind = form.kind();
            let path = format!("/members/{}/actions", place.id);
            let done = visit.send_to_bot(Method::POST, &path, &form.body()).await;
            done.map_err(from_bot).map(|answer| {
                let named = [("action", kind.as_str())];
                // Done on Discord, but not kept in their record.
                if answer["recordFailed"].as_bool().unwrap_or_default() {
                    Said::Partly(text_with("mcm_action_record_failed", &named))
                } else {
                    Said::Done(text_with("mcm_action_done", &named))
                }
            })
        }
    };
    answer(&engine, &visit, request, place, written).await
}

/// `POST /members/{user_id}/case/verification`: asks them to prove who they are.
pub async fn ask_verification(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let path = format!("/members/{}/actions", place.id);
    let body = json!({ "type": "REQUEST_VERIFICATION", "reason": text("mcm_verif_reason") });
    let written = ask_bot(&visit, &request, &path, &body).await;
    let said = written.map(|()| Said::Done(text("mcm_verif_sent")));
    answer(&engine, &visit, request, place, said).await
}

/// `POST /members/{user_id}/case/reputation/reset`
pub async fn reset_reputation(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let body = json!({ "scope": "member", "userId": place.id });
    let written = ask_bot(&visit, &request, "/reputation/reset", &body).await;
    answer(
        &engine,
        &visit,
        request,
        place,
        written.map(|()| Said::Nothing),
    )
    .await
}

/// `POST /members/{user_id}/case/reputation/adjust`: points given to them, or taken.
pub async fn adjust_reputation(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let form = request.form::<PointsAdjustment>(PointsAdjustment::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Err(form) => Err(why_refused(form.forms())),
        Ok(form) => {
            let body = form.into_form().body_for(&place.id);
            let path = "/reputation/adjustments";
            let answer = visit.send_to_bot(Method::POST, path, &body).await;
            answer
                .map(|_| Said::Done(text("api_ok_adjust_reputation")))
                .map_err(from_bot)
        }
    };
    answer(&engine, &visit, request, place, written).await
}

async fn ask_bot(visit: &Visit, request: &Page, path: &str, body: &Value) -> Result<(), Failure> {
    check_action(request).await?;
    let answer = visit.send_to_bot(Method::POST, path, body).await;
    answer.map(|_| ()).map_err(from_bot)
}

/// `POST /members/{user_id}/case/note`: what the moderators know of them.
pub async fn write_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let form = request.form::<ModeratorNote>(ModeratorNote::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Err(form) => Err(why_refused(form.forms())),
        Ok(form) => {
            let body = json!({ "note": form.into_form().note() });
            read_answer_or_why::<Value>(async {
                let member = Own(visit.member.clone());
                let of = path_with("user_id", &place.id)?;
                moderator_note::write(visit.engine(), member, of, JsonBody(body)).await
            })
            .await
            .map(|_| Said::Nothing)
            .map_err(from_bot)
        }
    };
    answer(&engine, &visit, request, place, written).await
}

/// `POST /members/{user_id}/case/linked-accounts`, for the administrators.
pub async fn link_account(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let mut form = request.form::<LinkedAccount>(LinkedAccount::NAME);
    form.of_member(&place.id);
    let written = match ValidationForm::try_form(form, &request).await {
        Err(form) => Err(why_refused(form.forms())),
        Ok(form) => {
            let (other, reason) = form.into_form().sent_to(&place.id);
            let body = json!({ "targetAccountId": other, "reason": reason });
            read_answer_or_why::<Value>(async {
                let of = path_with("user_id", &place.id)?;
                let member = visit.member.clone();
                double_accounts::link_member(visit.engine(), member, of, JsonBody(body)).await
            })
            .await
            .map(|_| Said::Done(text("mcm_link_success")))
            .map_err(from_bot)
        }
    };
    answer(&engine, &visit, request, place, written).await
}

/// `POST /members/{user_id}/case/linked-accounts/{account_id}/remove`, for the
/// administrators.
pub async fn unlink_account(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let account = request.get_path("account_id").unwrap_or_default();
    let written = match check_action(&request).await {
        Err(why) => Err(why),
        Ok(()) => read_answer_or_why::<Value>(async {
            let pair = path_of(json!({ "user_id": place.id, "target_id": account }))?;
            double_accounts::unlink_member(visit.engine(), visit.member.clone(), pair).await
        })
        .await
        .map(|_| Said::Nothing)
        .map_err(from_bot),
    };
    answer(&engine, &visit, request, place, written).await
}

/// `POST /members/{user_id}/case/sanctions/reports/{report_id}`: the report then
/// shows as it is read.
pub async fn change_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    report_changes::check(&engine.db, &visit.member).await?;
    let Some(mut place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let changed = sanctions::change_report(&engine, &visit, &request).await;
    if let Ok(Some(sanction)) = &changed {
        place.tab = Some(Tab::Sanctions.id().to_string());
        place.query = format!("sanction={}", urlencoding::encode(sanction));
    }
    let said = changed.map(|_| Said::Done(text("sc_report_updated")));
    answer(&engine, &visit, request, place, said).await
}

/// The file as it is once written, or why it isn't.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    place: Place,
    written: Result<Said, Failure>,
) -> Result<Response, Failure> {
    let page = place.address();
    let said = match written {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    let is_in_window = super::is_in_window(&request.headers)
        || request
            .headers
            .get("hx-target")
            .is_some_and(|target| target != ROOT);
    if !is_from_htmx(&request.headers) {
        // Said by the page that opens.
        match said {
            Said::Nothing => {}
            Said::Done(said) => {
                success!(request.notices => said);
            }
            Said::Partly(said) => {
                warning!(request.notices => said);
            }
        }
        return Ok(leaving_for(&request, &page));
    }
    let answer = if is_in_window {
        StatusCode::NO_CONTENT.into_response()
    } else {
        let Query(asked) = query_in::<Asked>(&format!("/?{}", place.query))?;
        let part = show(engine, visit, request, place.id, place.tab, asked).await?;
        moved_to(part, &page)
    };
    Ok(match said {
        Said::Nothing => answer,
        Said::Done(said) => saying(answer, &said),
        Said::Partly(said) => saying_partly(answer, &said),
    })
}
