//! `/dashboard/{guild_id}/security/filters/simulator?rule=…`: a rule of the
//! filters played again on the server's past messages (`/automod/simulate`), as
//! `RuleSimulator.svelte`. Its fields start from the saved settings. The bot plays the
//! rules about scams: their addresses are in its memory.
mod report;
mod routes;
mod rule_in_service;
mod saved_rule;
mod texts;
mod tried_rule;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use self::report::Report;
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    security::{
        answers::{blank, from_bot, in_place_of, show_page_again},
        filter_tabs::{FILTERS, filter_page, filter_tabs},
    },
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use forms_settings_cards::{CardSettings, Kind, Written};
use guild_automod::rule_simulation;
use page_settings_cards::{Config, read_sent};
use saved_rule::{save_rule, saved_rule, saved_under};
use tools::{
    figures::measures::PageTab,
    forms::{
        htmx_forms::{is_from_htmx, refused, saying_failed, with_failure_message},
        htmx_places::page_again,
    },
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};
use tried_rule::{Asked, KINDS, SimField, fields_of, setting};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/automod_simulator.html";

/// What is under the tabs of the page: the rule, and its report.
const PARTS: &str = "pages/dashboard/security/_automod_simulator.html";

const REPORT: &str = "pages/dashboard/security/_simulation_report.html";

const TAB: &str = "simulator";

const MODULE: &str = "automod";

/// The field of the free expression.
const PATTERN: &str = "pattern";

/// How many days back a rule may be played.
const DAYS: [&str; 3] = ["1", "7", "30"];

/// `/automod`, `/raid-protection`.
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    config: Config,
}

#[derive(Serialize)]
struct SimulatorPage {
    is_off: bool,
    module: PageModule,
    tabs: Vec<PageTab>,
    content: Option<Content>,
    /// `None` until a rule is played.
    report: Option<Report>,
    text: &'static Texts,
}

/// The report alone, under the same names.
#[derive(Serialize)]
struct ShownReport {
    report: Option<Report>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Content {
    may_apply: bool,
    kind: &'static str,
    kinds: Vec<PageTab>,
    fields: Vec<SimField>,
    /// Two numbers, side by side.
    paired: bool,
    /// Whether the rule is in service, to compare with.
    has_baseline: bool,
    /// This rule, its fields as saved, where the form is sent.
    address: String,
    /// Where its settings are carried over to the filters.
    apply: String,
    /// Whether the filters have such a rule.
    may_carry: bool,
}

pub async fn automod_simulator(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let kind = asked.unwrap_or_default().kind();
    show(&engine, &visit, request, kind, None).await
}

/// `POST /security/filters/simulator?rule=…`: plays the rule as the form holds it.
pub async fn simulate(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let kind = asked.unwrap_or_default().kind();
    let (report, sent) = match play(&engine, &visit, &request, kind).await {
        Ok(played) => played,
        Err(why) => return Ok(refused(&request, why, &address_of(&visit, kind)).await),
    };
    if !is_from_htmx(&request.headers) {
        return show(&engine, &visit, request, kind, Some((report, sent))).await;
    }
    let shown = ShownReport {
        report: Some(report),
        text: kept_texts(texts::TEXTS),
    };
    Ok(render_page(request, REPORT, None, "simulator", &shown))
}

/// `POST /security/filters/simulator/settings?rule=…`: writes the settings of the
/// rule in the filters, turned on.
pub async fn apply_rule(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let kind = asked.unwrap_or_default().kind();
    let page = address_of(&visit, kind);
    let answer = match save_rule(&visit, &request, kind).await {
        Ok(answer) => answer,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    // Saved, but Discord doesn't have it.
    let warning = answer.get("syncWarning").and_then(Value::as_str);
    if !is_from_htmx(&request.headers) {
        if let Some(warning) = warning {
            runique::error!(request.notices => warning);
            return Ok(show_page_again(&request, None, &page).await);
        }
        return Ok(show_page_again(&request, Some("sim_applied"), &page).await);
    }
    let parts = in_place_of(
        "#simulator",
        show(&engine, &visit, request, kind, None).await?,
    );
    Ok(match warning {
        Some(warning) => saying_failed(parts, warning),
        None => with_failure_message(parts, &text("sim_applied")),
    })
}

fn address_of(visit: &Visit, kind: &str) -> String {
    format!("{}?rule={kind}", filter_page(visit.guild_id(), TAB))
}

/// What the rule sent finds, and that rule.
async fn play(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    kind: &str,
) -> Result<(Report, Config), Failure> {
    let (fields, baseline) = fields_of(visit, kind).await?;
    let mut settings: Vec<_> = fields.iter().map(SimField::setting).collect();
    let days = DAYS.map(String::from).to_vec();
    settings.push(setting("days", Kind::Choice(days, Written::Number)));
    settings.push(setting("compare", Kind::Switch));
    let mut rule = read_sent(request, [], settings).await?;
    let days = rule.remove("days");
    let is_compared = rule.remove("compare") == Some(Value::Bool(true));
    let timezone = request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get("tz"));
    let sent = rule.clone();
    rule.insert("kind".to_string(), kind.into());
    let body = json!({
        "rule": rule,
        "baseline": baseline.filter(|_| is_compared),
        "days": days,
        "tz": timezone,
    });
    // The baseline is always of the same kind.
    let answer = if rule_simulation::is_about_scams(body.get("rule")) {
        visit
            .send_to_bot(Method::POST, "/automod/simulate", &body)
            .await
            .map_err(from_bot)?
    } else {
        let played = rule_simulation::simulate(engine, &visit.member, &body).await?;
        serde_json::to_value(played)?
    };
    let answer = serde_json::from_value(answer).map_err(|why| {
        tracing::error!(%why, "simulation de règle illisible");
        Failure::refused(StatusCode::BAD_GATEWAY, &text("save_failed"))
    })?;
    let report = Report::of(answer, visit.guild_id(), kind == "keywords");
    Ok((report, sent))
}

/// The page, or its parts for htmx. `played`: the report, and the rule it is of.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    kind: &'static str,
    played: Option<(Report, Config)>,
) -> Result<Response, Failure> {
    let (shell, saved) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, FILTERS, &request.headers),
        saved_rule(visit, kind),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let here = filter_page(id, TAB);
    let may_apply = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let (report, sent) = played.unzip();
    let content = saved.map(|(mut fields, baseline)| {
        if let Some(sent) = &sent {
            for field in &mut fields {
                field.put_back(sent);
            }
        }
        Content {
            may_apply,
            kind,
            kinds: KINDS
                .iter()
                .map(|(value, icon, label)| PageTab {
                    label: text(label),
                    icon,
                    href: format!("{here}?rule={value}"),
                    active: *value == kind,
                })
                .collect(),
            paired: fields.len() == 2 && !fields[0].lines,
            fields,
            has_baseline: baseline.is_some(),
            address: format!("{here}?rule={kind}"),
            apply: format!("{here}/settings?rule={kind}"),
            may_carry: saved_under(kind).is_some(),
        }
    });
    let page = SimulatorPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, FILTERS),
        tabs: filter_tabs(id, TAB),
        content,
        report,
        text: kept_texts(texts::TEXTS),
    };
    let form = blank::<CardSettings>(&request, CardSettings::NAME);
    request.context.insert("cards_form", &form);
    if shell.is_none() && page.content.is_none() {
        // The whole page says what can't be read.
        return Ok(page_again());
    }
    let template = if shell.is_some() { TEMPLATE } else { PARTS };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "simulator",
        &page,
    ))
}
