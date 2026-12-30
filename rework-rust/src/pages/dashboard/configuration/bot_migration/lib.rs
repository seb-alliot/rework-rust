//! `/dashboard/{guild_id}/migration`, as `Migration.svelte`: what Kotbo can take
//! over from a server already set up, in the order the questions come: which
//! bots are there, what was found on the server, and what is left to redo by
//! hand. Nothing is written before the staff ticks a proposal.
mod found_ids;
mod plan;
mod routes;
mod shown_plan;
mod texts;

use runique::{http::request::Request as Page, prelude::*, success};

use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use forms_bot_migration::{BotExport, TickedProposals};
use found_ids::{assign_ids, show_found_ids};
use tools::{
    forms::htmx_forms::{is_from_htmx, refused, saying_partly, why_refused, with_failure_message},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text_with},
    },
};

pub use plan::Plan;
pub use routes::routes;
pub use shown_plan::{ShownPlan, shown_plan};

const TEMPLATE: &str = "pages/dashboard/configuration/bot_migration.html";

/// What htmx swaps: the page, and what an export holds.
const PART: &str = "pages/dashboard/configuration/_bot_migration_content.html";

const FOUND_PART: &str = "pages/dashboard/configuration/_bot_migration_found_ids.html";

const PATH: &str = "/migration";

// ── What the page shows ─────────────────────────────────────────────────────

/// What `pages/dashboard/configuration/bot_migration.html` shows.
#[derive(Serialize)]
struct MigrationPage {
    address: String,
    setup: String,
    /// The page opens before the server is read: it asks for its own content behind.
    awaits: bool,
    /// The server couldn't be read: the page says the scan is unavailable.
    plan: Option<ShownPlan>,
    proposals: TickedProposals,
    export: BotExport,
    text: &'static Texts,
}

pub async fn migration(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    show(&engine, &visit, request).await
}

/// `POST /migration/apply`: takes over what is ticked.
pub async fn apply_proposals(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), PATH);
    let sent = request.form::<TickedProposals>(TickedProposals::NAME);
    let form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &back).await),
    };
    let done = match guild_bot_migration::take_over(&engine, &visit.member, form.keys()).await {
        Ok(done) => done,
        Err(failure) => return Ok(refused(&request, failure, &back).await),
    };
    let (applied, skipped) = (done.applied.len(), done.skipped.len());
    let numbers = [
        ("applied", applied.to_string()),
        ("skipped", skipped.to_string()),
    ];
    let numbers = numbers
        .each_ref()
        .map(|(name, count)| (*name, count.as_str()));
    if skipped > 0 {
        let said = text_with("mig_applied_partial", &numbers);
        show_page_again(&engine, &visit, request, &said, saying_partly).await
    } else {
        let said = text_with("mig_applied", &numbers);
        show_page_again(&engine, &visit, request, &said, with_failure_message).await
    }
}

/// The server as it is then: what was found is read again.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    said: &str,
    say: fn(Response, &str) -> Response,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    }
    Ok(say(show(engine, visit, request).await?, said))
}

/// What was found on the server; `None` when it can't be read. Also what the setup of a
/// server shows.
pub async fn read_plan(engine: &AEngine, visit: &Visit) -> Option<Plan> {
    let plan = guild_bot_migration::plan_for(&engine.db, &visit.member).await;
    let plan = plan.and_then(|plan| Ok(serde_json::from_value(plan)?));
    match plan {
        Ok(plan) => Some(plan),
        Err(failure) => {
            let why = failure.said();
            tracing::warn!(
                guild_id = visit.guild_id(),
                ?why,
                "reprise d'un autre bot illisible"
            );
            None
        }
    }
}

/// The page, which waits for what is found on the server, or its part for htmx, with it.
async fn show(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let id = visit.guild_id();
    let is_part = is_from_htmx(&request.headers);
    let plan = if is_part {
        read_plan(engine, visit).await
    } else {
        None
    };
    let page = MigrationPage {
        address: link_to(id, PATH),
        setup: link_to(id, "/setup"),
        awaits: !is_part,
        plan: plan.map(shown_plan),
        proposals: request.form::<TickedProposals>(TickedProposals::NAME),
        export: request.form::<BotExport>(BotExport::NAME),
        text: kept_texts(texts::TEXTS),
    };
    if is_part {
        return Ok(render_page(request, PART, None, "migration", &page));
    }
    let Some((shell, _)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "migration",
        &page,
    ))
}
