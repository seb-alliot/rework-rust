//! What the page changes. The settings, the clans and the debts are written here;
//! the bot does what touches every member: spreading them, closing a season,
//! starting over. It also counts the points given by hand.
use chrono_tz::Tz;
use runique::{
    axum::{body::Body, extract::rejection::PathRejection, http},
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{InPath, MODULE, PART, PATH, Tab, answer::Overview, load, points, tab_in};
use crate::{
    bot::relay::Refusal,
    common::{format::iso_date, request::JsonBody, response::Failure},
    formulaires::clans::{
        ClanBets, ClanDetails, ClanGains, ClanSharing, DebtClearing, HandGivenPoints, SeasonPlan,
    },
    guild::{
        access::Own,
        clans::{changes, debts, settings},
        modules::switch,
    },
    pages::dashboard::{
        leveling::seasons::instant,
        shared::{
            htmx_forms::{check_action, is_from_htmx, refused, saved, saying, why_refused},
            member_visit::{Visit, render_page},
            refusal_texts,
            route_answers::{path_with, query_in, read_answer_or_why},
            translated_texts::{Texts, number, text, text_with, texts},
        },
    },
};

/// The clans, the season and the task: what changes without the settings.
pub(super) const LIVE_PARTS: &str = "pages/dashboard/leveling/_clan_live_parts.html";
const DEBTS: &str = "pages/dashboard/leveling/_clan_debts.html";
const GIVING: &str = "pages/dashboard/leveling/_clan_giving.html";

const SETTINGS_SAVED: &str = "clan_success_settings_saved";

/// The points to give, drawn alone.
#[derive(Serialize)]
struct GivingPart {
    shown: points::Giving,
    address: String,
    may_manage: bool,
    text: Texts,
}

/// `POST /clans` and `POST /clans/{tab}`: the settings of the tab.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab_in(in_path);
    let here = tab.address(visit.guild_id());
    let sent = match tab {
        Tab::Clans => {
            sent_by::<ClanSharing>(&request, ClanSharing::NAME, ClanSharing::settings).await
        }
        Tab::Points => sent_by::<ClanGains>(&request, ClanGains::NAME, ClanGains::settings).await,
        Tab::Bets => sent_by::<ClanBets>(&request, ClanBets::NAME, ClanBets::settings).await,
        Tab::Seasons => return plan_season(&engine, &visit, request, &here).await,
        Tab::Admin => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    // What was typed stays in the page when it is refused.
    let sent = match sent {
        Ok(sent) => sent,
        Err(failure) => return Ok(refused(&request, failure, &here).await),
    };
    if let Err(refusal) = change_settings(&visit, sent).await {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    done(
        &engine,
        &visit,
        request,
        tab,
        PART,
        Some(text(SETTINGS_SAVED)),
    )
    .await
}

/// The settings the form `F` holds.
async fn sent_by<F: RuniqueForm>(
    request: &Page,
    name: &'static str,
    settings: fn(&F) -> Map<String, Value>,
) -> Result<Map<String, Value>, Failure> {
    let form = request.form::<F>(name);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(settings(&form.into_form())),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// `PATCH /clans`: only what is sent changes.
pub async fn change_settings(visit: &Visit, sent: Map<String, Value>) -> Result<(), Refusal> {
    read_answer_or_why::<Value>(async {
        let mut request = http::Request::new(Body::from(Value::Object(sent).to_string()));
        *request.method_mut() = Method::PATCH;
        let json = HeaderValue::from_static("application/json");
        request
            .headers_mut()
            .insert(http::header::CONTENT_TYPE, json);
        settings::write(visit.engine(), Own(visit.member.clone()), request).await
    })
    .await
    .map(|_| ())
}

/// Both dates, on the clock of the member; on that of the server without script.
async fn plan_season(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    here: &str,
) -> Result<Response, Failure> {
    let form = request.form::<SeasonPlan>(SeasonPlan::NAME);
    let plan = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), here).await),
    };
    let (Some(starts), Some(ends)) = (plan.starts_at(), plan.ends_at()) else {
        let failure = wrong("clan_err_invalid_dates");
        return Ok(refused(&request, failure, here).await);
    };
    let zone = match plan.zone().parse::<Tz>() {
        Ok(zone) => zone,
        Err(_) => visit.timezone(engine).await?,
    };
    let (starts, ends) = (instant(starts, &zone), instant(ends, &zone));
    if starts >= ends {
        let failure = wrong("clan_err_end_before_start");
        return Ok(refused(&request, failure, here).await);
    }
    let dates = Map::from_iter([
        (
            "clanSeasonStartsAt".to_string(),
            json!(iso_date(&starts.naive_utc())),
        ),
        (
            "clanSeasonEndsAt".to_string(),
            json!(iso_date(&ends.naive_utc())),
        ),
    ]);
    change_planning(engine, visit, request, dates, "clan_success_planning_saved").await
}

/// `POST /clans/seasons/forget`: no season follows by itself any more.
pub async fn forget_planning(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let dates = Map::from_iter([
        ("clanSeasonStartsAt".to_string(), Value::Null),
        ("clanSeasonEndsAt".to_string(), Value::Null),
    ]);
    let said = "clan_success_planning_reset";
    change_planning(&engine, &visit, request, dates, said).await
}

async fn change_planning(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    dates: Map<String, Value>,
    said: &str,
) -> Result<Response, Failure> {
    if let Err(refusal) = change_settings(visit, dates).await {
        let here = Tab::Seasons.address(visit.guild_id());
        return Ok(refused(&request, told(refusal), &here).await);
    }
    done(engine, visit, request, Tab::Seasons, PART, Some(text(said))).await
}

/// `template`, what changed of the tab, for htmx; else the page. `said`: `None`
/// when what is shown says it.
pub(super) async fn done(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: Tab,
    template: &str,
    said: Option<String>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&tab.address(visit.guild_id())).into_response());
    }
    let Some((_, page)) = load(engine, visit, &request, tab).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_readable = match template {
        LIVE_PARTS => page.list.is_some(),
        DEBTS => page.bets.is_some(),
        _ => true,
    };
    let answer = if is_readable {
        render_page(request, template, None, "clans", &page)
    } else {
        // Done all the same: the page is read again later.
        StatusCode::NO_CONTENT.into_response()
    };
    Ok(match said {
        Some(said) => saying(answer, &said),
        None => saved(answer),
    })
}

/// `POST /clans/module/resume`: a full reset stopped the clans, while the module
/// itself stays on.
pub async fn resume(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    // The button is over every tab: the address says which one.
    let tab = Tab::named(request.get_query("tab"));
    let path = format!("/modules/{MODULE}");
    let body = json!({ "status": "active" });
    let answer = match visit.send_to_bot(Method::PUT, &path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => {
            let here = tab.address(visit.guild_id());
            return Ok(refused(&request, told(refusal), &here).await);
        }
    };
    switch::record_answer(&engine, &visit.member, answer).await?;
    done(&engine, &visit, request, tab, PART, None).await
}

/// `POST /clans/deeds/{deed}`: what the bot does to all the clans.
pub async fn run_deed(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (deed, said) = match request.get_path("deed") {
        Some("clear") => ("clear", "clan_success_clear_started"),
        Some("distribute") => ("distribute", "clan_success_distribute_started"),
        Some("reset-season") => ("reset-season", "clan_success_season_started"),
        Some("reset-all") => ("reset-all", "clan_success_reset_all"),
        Some("rollback-season") => ("rollback-season", "clan_success_rollback"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let tab = Tab::named(request.get_query("tab"));
    let path = format!("{PATH}/{deed}");
    if let Err(refusal) = visit.send_to_bot(Method::POST, &path, &json!({})).await {
        let here = tab.address(visit.guild_id());
        return Ok(refused(&request, told(refusal), &here).await);
    }
    // Next to the settings of the clans, which may be under edit.
    let template = if tab == Tab::Clans { LIVE_PARTS } else { PART };
    done(&engine, &visit, request, tab, template, Some(text(said))).await
}

/// `POST /clans/list/{clan_id}`: the clan, `new` for one more.
pub async fn save_clan(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let here = Tab::Clans.address(visit.guild_id());
    let form = request.form::<ClanDetails>(ClanDetails::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let filled = |name: &str| {
        let value = form.cleaned::<String>(name);
        value.filter(|value| !value.is_empty())
    };
    let clan = JsonBody(json!({
        "name": filled("name"),
        "description": filled("description"),
        "roleId": filled("role_id"),
        "generalChannelId": filled("general_channel_id"),
        "leaderRoleId": filled("leader_role_id"),
    }));
    let id = request.get_path("clan_id").unwrap_or_default();
    let own = Own(visit.member.clone());
    let (written, said) = if id == "new" {
        let created = changes::create(visit.engine(), own, clan);
        let created = read_answer_or_why::<Value>(created).await;
        (created, "clan_success_created")
    } else {
        let changed = read_answer_or_why::<Value>(async {
            changes::change(visit.engine(), own, path_with("clan_id", id)?, clan).await
        });
        (changed.await, "clan_success_edited")
    };
    show_clans(&engine, &visit, request, written, said).await
}

/// `POST /clans/list/{clan_id}/delete`.
pub async fn remove_clan(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("clan_id").unwrap_or_default();
    let removed = read_answer_or_why::<Value>(async {
        let own = Own(visit.member.clone());
        changes::remove(visit.engine(), own, path_with("clan_id", id)?).await
    })
    .await;
    show_clans(&engine, &visit, request, removed, "clan_success_deleted").await
}

async fn show_clans(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Refusal>,
    said: &str,
) -> Result<Response, Failure> {
    if let Err(refusal) = written {
        let here = Tab::Clans.address(visit.guild_id());
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let said = Some(text(said));
    done(engine, visit, request, Tab::Clans, LIVE_PARTS, said).await
}

/// `POST /clans/points/{whom}/{way}`: points by hand to a `clan` or a `member`; the
/// way is `add` or `remove`.
pub async fn give_points(visit: Visit, request: Page) -> Result<Response, Failure> {
    let here = Tab::Points.address(visit.guild_id());
    let is_member = match request.get_path("whom") {
        Some("clan") => false,
        Some("member") => true,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let way = match request.get_path("way") {
        Some("add") => 1,
        Some("remove") => -1,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let form = request.form::<HandGivenPoints>(HandGivenPoints::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let Some(amount) = form.amount() else {
        let failure = wrong("clan_err_invalid_amount");
        return Ok(refused(&request, failure, &here).await);
    };
    let amount = amount * way;
    let body = if is_member {
        json!({ "clanId": null, "userId": form.member(), "amount": amount })
    } else {
        json!({ "clanId": form.clan(), "amount": amount })
    };
    let path = format!("{PATH}/points");
    let answer = match visit.send_to_bot(Method::POST, &path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => return Ok(refused(&request, told(refusal), &here).await),
    };
    // What repaid a debt didn't reach the ranking: it is said.
    let repaid = answer["debtRepaid"].as_i64().unwrap_or(0);
    let said = match is_member {
        true if repaid > 0 => text_with("clan_points_debt_repaid", &[("amount", &number(repaid))]),
        true => text("clan_success_member_points_adjusted"),
        false => text("clan_success_points_adjusted"),
    };
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        return Ok(Redirect::to(&here).into_response());
    }
    let overview = if is_member {
        None
    } else {
        visit.ask_bot::<Overview>(PATH).await
    };
    let part = GivingPart {
        shown: points::giving(overview.as_ref(), is_member, &request),
        address: super::link_to(visit.guild_id(), PATH),
        // Only who may give points has it drawn again.
        may_manage: true,
        text: texts(super::texts::TEXTS),
    };
    let part = render_page(request, GIVING, None, "clans", &part);
    Ok(saying(part, &said))
}

/// `POST /clans/bets/debts/{user_id}/clear`: with what is still staked when the box
/// of the window is checked.
pub async fn clear_debt(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let here = Tab::Bets.address(visit.guild_id());
    let form = request.form::<DebtClearing>(DebtClearing::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let debtor = request.get_path("user_id").unwrap_or_default();
    let asked = if form.takes_stakes_of(debtor) {
        "/debts?engaged=1"
    } else {
        "/debts"
    };
    let cleared = read_answer_or_why::<Value>(async {
        let own = Own(visit.member.clone());
        let debtor = path_with("user_id", debtor)?;
        debts::clear(visit.engine(), own, debtor, query_in(asked)?).await
    })
    .await;
    let cleared = match cleared {
        Ok(cleared) => cleared,
        Err(refusal) => return Ok(refused(&request, told(refusal), &here).await),
    };
    // What stays owed is what the route says, not what the page showed.
    let left = cleared["remaining"].as_i64().unwrap_or(0);
    let said = if left > 0 {
        text_with(
            "clan_bets_debt_cleared_partial",
            &[("amount", &number(left))],
        )
    } else {
        text("clan_bets_debt_cleared")
    };
    done(&engine, &visit, request, Tab::Bets, DEBTS, Some(said)).await
}

fn wrong(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text(why))
}

fn told(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::why(refusal))
}
