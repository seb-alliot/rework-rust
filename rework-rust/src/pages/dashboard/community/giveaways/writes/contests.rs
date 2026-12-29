//! The contests.
use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{answer, settings::look_of_the_bot};
use crate::Bonus;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    community::bot_deeds::done_by,
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        server_choices,
    },
};
use guild_core::access::Own;
use guild_giveaways::{
    draws,
    formulaires::{Ending, GiveawayTemplate},
};
use tools::writing::clock::Clock;
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, why_refused},
    writing::translated_texts::{Texts, text, texts},
};

const BONUS_LINE: &str = "pages/dashboard/community/_giveaway_bonus_line.html";

/// The weight a role starts with.
const FIRST_WEIGHT: i64 = 2;

/// `POST /giveaways/contests/launch`
pub async fn launch(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match window_in(&request).await {
        Ok(window) => {
            let minutes = lasts(&engine, &visit, &window).await?;
            let contest = window.contest(minutes, &look_of_the_bot(&visit).await);
            let member = Own(visit.member.clone());
            let launched = draws::launch(visit.engine(), member, JsonBody(contest));
            let launched = done_by(launched).await;
            launched.map(|_| vec!["api_ok_create_giveaway"])
        }
        Err(failure) => Err(failure),
    };
    let said = text("e8_giveaways_success_create");
    answer(&engine, &visit, request, written, &said).await
}

/// `POST /giveaways/contests/{contest_id}/{deed}`: `end`, `reroll` or `delete`.
pub async fn change_contest(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("contest_id").unwrap_or_default();
    let named = || path_with("giveaway_id", id);
    let (shared, member) = (visit.engine(), Own(visit.member.clone()));
    let (written, said) = match request.get_path("deed") {
        Some("end") => (
            done_by(draws::end(shared, member, named()?)).await,
            "e8_giveaways_success_end",
        ),
        Some("reroll") => (
            done_by(draws::draw_again(shared, member, named()?)).await,
            "e8_giveaways_success_reroll",
        ),
        Some("delete") => (
            done_by(draws::remove(shared, member, named()?)).await,
            "e8_giveaways_success_delete",
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = written.map(|_| Vec::new());
    answer(&engine, &visit, request, written, &text(said)).await
}

/// `GET /giveaways/bonus/new?bonusRoleToAdd=`: one more role with more chances.
pub async fn new_bonus(
    Query(written): Query<StrMap>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Response {
    #[derive(Serialize)]
    struct Added {
        entry: Bonus,
        text: Texts,
    }
    let picked = written.get("bonusRoleToAdd").map(String::as_str);
    let roles = server_choices::roles(&visit).await.unwrap_or_default();
    let role = roles
        .into_iter()
        .find(|role| Some(role.id.as_str()) == picked);
    let Some(role) = role else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let line = Added {
        entry: Bonus {
            role_id: role.id,
            name: role.name,
            weight: FIRST_WEIGHT,
        },
        text: texts(&["giv_cfg_bonus_remove", "giv_cfg_bonus_weight"]),
    };
    render_page(request, BONUS_LINE, None, "added", &line)
}

pub(super) async fn window_in(request: &Page) -> Result<GiveawayTemplate, Failure> {
    let mut form = request.form::<GiveawayTemplate>(GiveawayTemplate::NAME);
    form.with_whole_numbers();
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// How many minutes the contest lasts, however its end is written; 0 for a date that
/// can't be read.
pub(super) async fn lasts(
    engine: &AEngine,
    visit: &Visit,
    window: &GiveawayTemplate,
) -> Result<i64, DbErr> {
    let ends = match window.ending() {
        Ending::After(minutes) => return Ok(minutes),
        Ending::At(None) => return Ok(0),
        Ending::At(Some(at)) => at,
    };
    let zone: Tz = visit.timezone(engine).await?;
    let now = Utc::now();
    let clock = Clock { zone, now };
    let left = (clock.instant(ends) - now).num_milliseconds();
    // Rounded up: the field has no seconds, and "ends at 8 pm" must not close at 7:59.
    Ok((left + 59_999).div_euclid(60_000))
}
