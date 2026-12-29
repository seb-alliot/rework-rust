//! The clans, their points and their debts.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{LIVE_PARTS, bad_request, show_page_again, told};
use crate::{PART, PATH, Tab, answer::Overview, points, read_overview};
use base_bot::relay::Refusal;
use base_database::data_server::data_server;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_clans::{
    changes, debts,
    formulaires::{ClanDetails, DebtClearing, HandGivenPoints},
    group_tasks::{clearing, distribution},
    hand_given_points, seasons,
};
use guild_core::access::Own;
use tools::{
    answers::route_answers::{path_with, query_in, read_answer_or_why, read_long_answer_or_why},
    forms::htmx_forms::{check_action, is_from_htmx, refused, why_refused, with_failure_message},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text, text_with},
    },
};

pub(super) const DEBTS: &str = "pages/dashboard/leveling/_clan_debts.html";

const GIVING: &str = "pages/dashboard/leveling/_clan_giving.html";

/// The points to give, drawn alone.
#[derive(Serialize)]
struct GivingPart {
    shown: points::Giving,
    address: String,
    may_manage: bool,
    text: &'static Texts,
}

/// What is done to all the clans.
#[derive(Clone, Copy)]
enum Deed {
    Clear,
    Distribute,
    ResetSeason,
    ResetAll,
    RollBackSeason,
}

impl Deed {
    /// With the name of what is said once it is started.
    fn named(name: &str) -> Option<(Self, &'static str)> {
        match name {
            "clear" => Some((Self::Clear, "clan_success_clear_started")),
            "distribute" => Some((Self::Distribute, "clan_success_distribute_started")),
            "reset-season" => Some((Self::ResetSeason, "clan_success_season_started")),
            "reset-all" => Some((Self::ResetAll, "clan_success_reset_all")),
            "rollback-season" => Some((Self::RollBackSeason, "clan_success_rollback")),
            _ => None,
        }
    }

    async fn run(self, visit: &Visit) -> Result<Value, Refusal> {
        let (engine, own) = (visit.engine(), Own(visit.member.clone()));
        match self {
            Self::Clear => read_long_answer_or_why(clearing::clear(engine, own)).await,
            Self::Distribute => {
                read_long_answer_or_why(distribution::distribute(engine, own)).await
            }
            Self::ResetSeason => end_season(visit).await,
            Self::ResetAll => read_long_answer_or_why(seasons::reset_all(engine, own)).await,
            Self::RollBackSeason => read_long_answer_or_why(seasons::roll_back(engine, own)).await,
        }
    }
}

/// The bot does it while the clans fight a raid, which only it settles.
async fn end_season(visit: &Visit) -> Result<Value, Refusal> {
    let (Extension(engine), member) = (visit.engine(), &visit.member);
    let data_id = data_server(&engine.db, &member.guild_id).await;
    let waits = seasons::waits_for_raid(&engine.db, &data_id).await;
    let waits = waits.map_err(|cause| {
        tracing::error!(%cause, "combat de clans en cours illisible");
        Refusal::from(StatusCode::INTERNAL_SERVER_ERROR)
    })?;
    if waits {
        let path = format!("{PATH}/reset-season");
        return visit.send_to_bot(Method::POST, &path, &json!({})).await;
    }
    read_long_answer_or_why(seasons::end_season(&engine, member)).await
}

/// `POST /clans/deeds/{deed}`: what is done to all the clans.
pub async fn act_on_all_clans(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let asked = request.get_path("deed").and_then(Deed::named);
    let Some((deed, said)) = asked else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let tab = Tab::named(request.get_query("tab"));
    if let Err(refusal) = deed.run(&visit).await {
        let here = tab.address(visit.guild_id());
        return Ok(refused(&request, told(refusal), &here).await);
    }
    // Next to the settings of the clans, which may be under edit.
    let template = if tab == Tab::Clans { LIVE_PARTS } else { PART };
    show_page_again(&engine, &visit, request, tab, template, Some(text(said))).await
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
    show_page_again(engine, visit, request, Tab::Clans, LIVE_PARTS, said).await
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
        let failure = bad_request("clan_err_invalid_amount");
        return Ok(refused(&request, failure, &here).await);
    };
    let amount = amount * way;
    let body = if is_member {
        json!({ "clanId": null, "userId": form.member(), "amount": amount })
    } else {
        json!({ "clanId": form.clan(), "amount": amount })
    };
    let own = Own(visit.member.clone());
    let given = hand_given_points::give_points(visit.engine(), own, JsonBody(body));
    let answer = match read_long_answer_or_why::<Value>(given).await {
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
        read_overview::<Overview>(&visit).await
    };
    let part = GivingPart {
        shown: points::giving(overview.as_ref(), is_member, &request),
        address: crate::link_to(visit.guild_id(), PATH),
        // Only who may give points has it drawn again.
        may_manage: true,
        text: kept_texts(crate::texts::TEXTS),
    };
    let part = render_page(request, GIVING, None, "clans", &part);
    Ok(with_failure_message(part, &said))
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
    show_page_again(&engine, &visit, request, Tab::Bets, DEBTS, Some(said)).await
}
