//! What the page changes. The routes of the seasons plan them, open them and close them.
use runique::chrono::{NaiveDateTime, NaiveTime, TimeDelta, TimeZone};
use runique::chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{ALL, Asked, PATH, form, load, show};
use base_bot::relay::Refusal;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_core::access::Own;
use guild_leveling::{
    formulaires::{PrizeLine, PrizeList, REWARDS, SeasonDetails},
    ranked_seasons::{
        season_closing::{self, missing_rewards},
        season_opening, season_planning, seasons,
    },
};
use tools::{
    answers::{
        refusal_texts,
        route_answers::{path_with, read_answer_or_why, read_long_answer_or_why},
    },
    forms::htmx_forms::{check_action, is_from_htmx, moved_to, refused},
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

/// A line of the form alone.
const LINE: &str = "pages/dashboard/leveling/_season_prize_line.html";
const LINE_TEXTS: &[&str] = &[
    "sea_btn_delete",
    "sea_reward_coins_label",
    "sea_reward_rank_label",
    "sea_reward_role_label",
    "sea_rotate_hint",
    "sea_rotate_label",
    "sea_tier_xp_label",
];

/// `POST /seasons`: a new season, or the one `?edit=` names.
pub async fn save_season(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let Some(loaded) = load(&engine, &visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Some(answer) = loaded.answer.as_ref() else {
        let failure = refusal_texts::refused_by_bot(StatusCode::BAD_GATEWAY.into());
        let here = asked.address(visit.guild_id());
        return Ok(refused(&request, failure, &here).await);
    };
    let edited = answer.edited(&asked);
    if asked.edit.is_some() && edited.is_none() {
        let refusal = known_refusal("sea_not_editable");
        return Ok(refused(&request, refusal, &all_of(&visit)).await);
    }
    let sent = form::sent_form(&request, edited, &loaded.reader(answer));
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(&visit, request, &asked, loaded, Some(form)).await,
    };
    let mut body = form.body();
    let last_second = NaiveTime::from_hms_opt(23, 59, 59).unwrap_or(NaiveTime::MIN);
    let dates = [
        ("startDate", form.start(), NaiveTime::MIN),
        ("endDate", form.end(), last_second),
    ];
    for (name, day, time) in dates {
        if let Some(day) = day {
            body.insert(
                name.into(),
                json!(instant(day.and_time(time), &loaded.zone)),
            );
        }
    }
    let body = JsonBody(Value::Object(body));
    let member = Own(visit.member.clone());
    let saved = match edited {
        Some(season) => {
            read_long_answer_or_why::<Value>(async {
                let season = path_with("season_id", &season.id)?;
                season_planning::change(visit.engine(), member, season, body).await
            })
            .await
        }
        None => read_long_answer_or_why(season_planning::plan(visit.engine(), member, body)).await,
    };
    let is_running = answer
        .active_season
        .as_ref()
        .is_some_and(|season| Some(&season.id) == asked.edit.as_ref());
    if let Err(refusal) = saved {
        form.forms_mut()
            .errors
            .push(refusal_texts::refusal_text(refusal));
        return show(&visit, request, &asked, loaded, Some(form)).await;
    }
    let after = Asked {
        tab: (!is_running).then(|| ALL.to_string()),
        ..Asked::default()
    };
    show_page_again(&engine, &visit, request, &after).await
}

/// `POST /seasons/{season_id}/{change}`: `start`, `end`, `retry` its rewards or
/// `delete`.
pub async fn change_season(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let Query(mut asked) = asked.unwrap_or_default();
    let season = request
        .get_path("season_id")
        .unwrap_or_default()
        .to_string();
    let member = Own(visit.member.clone());
    let named = path_with("season_id", &season)?;
    let changed: Result<Value, Refusal> = match request.get_path("change") {
        Some("start") => {
            let started = season_opening::start(visit.engine(), member, named);
            let changed = read_long_answer_or_why(started).await;
            if changed.is_ok() {
                asked = Asked::default();
            }
            changed
        }
        // Discord takes its time to give the roles: they are given even if the page leaves.
        Some("end") => {
            read_long_answer_or_why(season_closing::end(visit.engine(), member, named)).await
        }
        Some("retry") => {
            let retried = missing_rewards::give_again(visit.engine(), member, named);
            read_long_answer_or_why(retried).await
        }
        Some("delete") => read_answer_or_why(seasons::remove(visit.engine(), member, named)).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    if let Err(refusal) = changed {
        let failure = refusal_texts::refused_by_bot(refusal);
        return Ok(refused(&request, failure, &asked.address(visit.guild_id())).await);
    }
    show_page_again(&engine, &visit, request, &asked).await
}

/// The page once it is written, at the address `asked` gives.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let address = asked.address(visit.guild_id());
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&address).into_response());
    }
    let Some(loaded) = load(engine, visit, &request.headers).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let part = show(visit, request, asked, loaded, None).await?;
    Ok(moved_to(part, &address))
}

/// What `season_prize_fields` takes.
#[derive(Serialize)]
struct NewLine {
    form: SeasonDetails,
    list: &'static str,
    row: form::Line,
    text: &'static Texts,
}

/// `GET /seasons/lines/{list}`: one more reward in the form. The lines it has are
/// sent along: the new one takes the first number left.
pub async fn new_line(
    Extension(engine): Extension<AEngine>,
    Query(written): Query<StrMap>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let list = request.get_path("list").and_then(PrizeList::named);
    let (Some(list), Some(loaded)) = (list, load(&engine, &visit, &request.headers).await?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_used = |at: &usize| written.contains_key(&list.field(*at, "from"));
    let used = (0..list.most_lines).filter(is_used).count();
    let Some(at) = (0..list.most_lines).find(|at| !is_used(at)) else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let mut form = request.form::<SeasonDetails>(SeasonDetails::NAME);
    form.offer(Vec::new(), &form::named(loaded.roles.choices(&[])));
    let line = PrizeLine {
        from: (list.name == REWARDS.name).then_some(used as i64 + 1),
        role_id: "",
        coins: 0,
        is_taken_back: false,
    };
    form.show_line(&list, at, &line);
    let line = NewLine {
        row: form::Line::at(&form, &list, at),
        list: list.name,
        form,
        text: kept_texts(LINE_TEXTS),
    };
    Ok(render_page(request, LINE, None, "line", &line))
}

fn all_of(visit: &Visit) -> String {
    format!("{}?tab={ALL}", link_to(visit.guild_id(), PATH))
}

fn known_refusal(code: &str) -> Failure {
    let mut refusal = Refusal::from(StatusCode::NOT_FOUND);
    refusal.code = Some(code.to_string());
    refusal_texts::refused_by_bot(refusal)
}

/// The instant of a time written on the clock of the server. One that the change
/// to summer time skips is that of an hour later.
pub fn instant(written: NaiveDateTime, zone: &Tz) -> DateTime<Utc> {
    zone.from_local_datetime(&written)
        .earliest()
        .or_else(|| {
            zone.from_local_datetime(&(written + TimeDelta::hours(1)))
                .earliest()
        })
        .map_or_else(|| written.and_utc(), |at| at.with_timezone(&Utc))
}
