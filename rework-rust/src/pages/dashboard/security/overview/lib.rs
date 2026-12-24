//! `/dashboard/{guild_id}/security`: the audit of the server, its score and
//! what it found, as `SecurityAudit.svelte`. The filters are those of the
//! address: `?severity=`, `?category=`, `?resolved=1`; its fixes send them too.
mod report;
mod routes;
mod shown_report;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success, warning,
};

use base::common::web::response::Failure;
use guild_core::access::Own;
use guild_raid_protection::security_audit;
use pages_core::dashboard::{
    layout::page_frame,
    security::answers::from_bot,
    shared::{
        answers::route_answers::{query_in, read_answer},
        forms::htmx_forms::{
            check_action, is_from_htmx, leaving_for, refused, saying_partly, with_failure_message,
        },
        page::{
            member_visit::{OwnVisit, Visit, render_page},
            page_links::{link_to, query_of},
        },
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};
use report::Answer;
use shown_report::{Shown, shown_report};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/overview.html";

/// All it shows, for htmx.
const PARTS: &str = "pages/dashboard/security/_overview.html";

const PATH: &str = "/security";

const MODULE: &str = "raid_protection";

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_close",
    "common_retry",
    "mp_module_off_title",
    "nav_modules",
    "sax_all",
    "sax_admins",
    "sax_apply",
    "sax_bots",
    "sax_bulk_desc",
    "sax_bulk_title",
    "sax_by_category",
    "sax_by_category_desc",
    "sax_confirmation",
    "sax_degraded",
    "sax_degraded_desc",
    "sax_desc",
    "sax_empty_filter",
    "sax_empty_filter_desc",
    "sax_enable_all",
    "sax_findings",
    "sax_members",
    "common_refresh",
    "sax_risky_desc",
    "sax_show_all",
    "sax_show_resolved",
    "sax_stat_critical",
    "sax_stat_info",
    "sax_stat_ok",
    "sax_stat_warning",
    "sax_title",
    "sax_unavailable",
    "sax_webhooks",
];

/// What the address asks, or what a fix sent.
#[derive(Default, Deserialize, Serialize)]
pub struct Asked {
    severity: Option<String>,
    category: Option<String>,
    resolved: Option<String>,
}

impl Asked {
    fn sent(request: &Page) -> Self {
        let sent = |name: &str| {
            let sent = request.prisme.checked_data()?.get(name)?;
            (!sent.is_empty()).then(|| sent.clone())
        };
        Self {
            severity: sent("severity"),
            category: sent("category"),
            resolved: sent("resolved"),
        }
    }

    fn address(&self, guild_id: &str) -> String {
        address(
            guild_id,
            self.severity.as_deref(),
            self.category.as_deref(),
            self.resolved.as_deref() == Some("1"),
        )
    }
}

/// The page, filtered.
fn address(
    guild_id: &str,
    severity: Option<&str>,
    category: Option<&str>,
    shows_resolved: bool,
) -> String {
    let query = query_of(&[
        ("severity", severity.unwrap_or_default()),
        ("category", category.unwrap_or_default()),
        ("resolved", if shows_resolved { "1" } else { "" }),
    ]);
    link_to(guild_id, &format!("{PATH}{query}"))
}

#[derive(Serialize)]
struct OverviewPage {
    is_off: bool,
    modules: String,
    /// The page, where its fixes are sent.
    here: String,
    asked: Asked,
    /// `None` when the bot doesn't answer.
    shown: Option<Shown>,
    text: Texts,
}

pub async fn overview(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}

/// `POST /security/fixes/one`: fixes the finding `findingId`. The bot changes the
/// server on Discord, as it does for all of them.
pub async fn fix_finding(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = request.prisme.checked_data();
    let body = json!({ "findingId": sent.and_then(|sent| sent.get("findingId")) });
    let fixed = ask_bot(&visit, &request, "/raid-protection/audit/fix", &body).await;
    let said = fixed.map(|answer| {
        let said = answer.get("message").and_then(Value::as_str);
        Said::Done(said.map_or_else(|| text("sa_fix_applied"), str::to_string))
    });
    answer(&engine, &visit, request, said).await
}

/// `POST /security/fixes/all`: makes all those that can't break anything.
pub async fn fix_all(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Outcome {
        applied: Vec<Named>,
        failed: Vec<Named>,
    }
    #[derive(Deserialize)]
    struct Named {
        title: String,
    }
    let path = "/raid-protection/audit/fix-all";
    let fixed = ask_bot(&visit, &request, path, &json!({})).await;
    let said = fixed.map(|answer| {
        let Outcome { applied, failed } = serde_json::from_value(answer).unwrap_or_default();
        if failed.is_empty() {
            let count = applied.len().to_string();
            return Said::Done(text_with("sa_fixes_applied", &[("count", &count)]));
        }
        let failed: Vec<&str> = failed.iter().map(|fix| fix.title.as_str()).collect();
        Said::Partly(format!(
            "{} : {}",
            text("sax_bulk_result"),
            failed.join(", ")
        ))
    });
    answer(&engine, &visit, request, said).await
}

/// What the page says once the bot has answered.
enum Said {
    Done(String),
    Partly(String),
}

async fn ask_bot(
    visit: &Visit,
    request: &Page,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    check_action(request).await?;
    visit
        .send_to_bot(Method::POST, path, body)
        .await
        .map_err(from_bot)
}

/// The page once it is fixed, or why it isn't.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    said: Result<Said, Failure>,
) -> Result<Response, Failure> {
    let asked = Asked::sent(&request);
    let page = asked.address(visit.guild_id());
    let said = match said {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    if !is_from_htmx(&request.headers) {
        match said {
            Said::Done(said) => {
                success!(request.notices => said);
            }
            Said::Partly(said) => {
                warning!(request.notices => said);
            }
        }
        return Ok(leaving_for(&request, &page));
    }
    let parts = show(engine, visit, request, asked).await?;
    Ok(match said {
        Said::Done(said) => with_failure_message(parts, &said),
        Said::Partly(said) => saying_partly(parts, &said),
    })
}

/// The page, or its parts for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
) -> Result<Response, Failure> {
    let (shell, zone, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        read_answer::<Answer>(async {
            security_audit::read(
                visit.engine(),
                Own(visit.member.clone()),
                query_in("/raid-protection/audit")?,
                visit.request_to("/raid-protection/audit"),
            )
            .await
        }),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let shown = answer
        .and_then(|answer| answer.report)
        .filter(|_| !is_off)
        .map(|report| shown_report(id, report, &asked, &zone));
    let page = OverviewPage {
        is_off,
        modules: link_to(id, "/modules"),
        here: link_to(id, PATH),
        asked,
        shown,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "overview", &page))
}
