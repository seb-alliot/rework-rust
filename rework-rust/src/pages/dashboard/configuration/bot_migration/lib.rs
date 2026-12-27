//! `/dashboard/{guild_id}/migration`, as `Migration.svelte`: what Kotbo can take
//! over from a server already set up, in the order the questions come: which
//! bots are there, what was found on the server, and what is left to redo by
//! hand. Nothing is written before the staff ticks a proposal.
mod found_ids;
mod plan;
mod routes;
mod shown_plan;
mod texts;

use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    success,
};

use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use forms_bot_migration::{BotExport, TickedProposals};
use found_ids::{assign_ids, show_found_ids};
use tools::{
    answers::refusal_texts,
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

// ── What the bot answers ────────────────────────────────────────────────────

// ── What the page shows ─────────────────────────────────────────────────────

/// What `pages/dashboard/configuration/bot_migration.html` shows.
#[derive(Serialize)]
struct MigrationPage {
    address: String,
    setup: String,
    /// The bot didn't answer, or refused: the page says the scan is unavailable.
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

/// `POST /migration/apply`: the bot, which found them, takes over what is ticked.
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
    let path = format!("{PATH}/apply");
    let body = json!({ "keys": form.keys() });
    let answer = match visit.send_to_bot(Method::POST, &path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => {
            let failure = Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal));
            return Ok(refused(&request, failure, &back).await);
        }
    };
    let count = |name: &str| answer[name].as_array().map_or(0, Vec::len);
    let (applied, skipped) = (count("applied"), count("skipped"));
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

/// The page, or its part for htmx.
async fn show(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let id = visit.guild_id();
    let is_part = is_from_htmx(&request.headers);
    let (plan, shell) = tokio::join!(visit.ask_bot::<Plan>(PATH), async {
        if is_part {
            return Ok(None);
        }
        page_frame::load(engine, &visit.member, PATH).await
    });
    let page = MigrationPage {
        address: link_to(id, PATH),
        setup: link_to(id, "/setup"),
        plan: plan.map(shown_plan),
        proposals: request.form::<TickedProposals>(TickedProposals::NAME),
        export: request.form::<BotExport>(BotExport::NAME),
        text: kept_texts(texts::TEXTS),
    };
    if is_part {
        return Ok(render_page(request, PART, None, "migration", &page));
    }
    let Some((shell, _)) = shell? else {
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
