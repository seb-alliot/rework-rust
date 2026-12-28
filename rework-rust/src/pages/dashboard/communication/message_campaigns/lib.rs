//! `/dashboard/{guild_id}/campaigns`: series of messages sent around a date.
//! One is written in a window, which htmx asks for: `?new=1`, or `?edit=` for a draft.
mod campaign;
mod routes;
mod window;
mod writes;

use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use campaign::{Answer, Campaign, Card, Step};
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{Visit, render_page},
};
use guild_campaigns as campaigns;
use tools::{
    answers::route_answers::read_answer,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};
use window::{StepFields, WINDOW_TEXTS, show_window};

pub use self::writes::{change_campaign, count_audience, create_campaign, new_step};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/communication/message_campaigns.html";

/// What the window and the buttons change, for htmx.
const PART: &str = "pages/dashboard/communication/_message_campaigns_content.html";

/// The window a campaign is written in.
const WINDOW: &str = "pages/dashboard/communication/_message_campaigns_window.html";

const PATH: &str = "/campaigns";
const MODULE: &str = "campaigns";

const TEXTS: &[&str] = &[
    "camp_back_to_draft",
    "camp_cancel_campaign",
    "camp_desc",
    "camp_edit",
    "camp_empty_action",
    "camp_empty_desc",
    "camp_empty_title",
    "camp_joins_no_code",
    "camp_launch",
    "camp_new",
    "camp_stat_failed",
    "camp_stat_joins",
    "camp_stat_reactions",
    "camp_stat_sent",
    "camp_step_failed",
    "camp_title",
    "common_delete",
    "common_error_occurred",
    "common_reason_no_permission",
    "common_refresh",
];

/// What `pages/dashboard/communication/message_campaigns.html` shows, and its
/// part.
#[derive(Serialize)]
struct CampaignsPage {
    is_off: bool,
    module: PageModule,
    may_manage: bool,
    address: String,
    /// `None` when the bot doesn't answer.
    campaigns: Option<Vec<Card>>,
    text: &'static Texts,
}

pub async fn campaigns(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let is_part = is_from_htmx(&request.headers);
    let edited = request.get_query("edit").map(str::to_string);
    if is_part && (edited.is_some() || request.get_query("new").is_some()) {
        return show_window(&engine, &visit, request, edited.as_deref()).await;
    }
    show(&engine, &visit, request).await
}

/// The members who came with the invite of each campaign; `None` when they can't be
/// read, or when no campaign counts them.
async fn joins_of(
    engine: &AEngine,
    visit: &Visit,
    shown: &[Campaign],
) -> Option<HashMap<String, i64>> {
    if !shown.iter().any(Campaign::counts_joins) {
        return None;
    }
    let joins = campaigns::joins_of_each(&engine.db, visit.guild_id()).await;
    joins
        .inspect_err(|error| tracing::warn!(%error, "arrivées des campagnes illisibles"))
        .ok()
}

/// The page, or its part for htmx.
async fn show(engine: &AEngine, visit: &Visit, request: Page) -> Result<Response, Failure> {
    let (shell, answer, zone) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        read_answer::<Answer>(campaigns::read(visit.engine(), visit.member.clone())),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let is_off = state.is_off(MODULE);
    let mut page = CampaignsPage {
        is_off,
        module: PageModule::of(&state, visit.guild_id(), MODULE, PATH),
        may_manage: visit.member.access.can_manage_settings(),
        address: link_to(visit.guild_id(), PATH),
        campaigns: None,
        text: kept_texts(TEXTS),
    };
    if let Some(Answer { campaigns }) = answer.filter(|_| !is_off) {
        let joins = joins_of(engine, visit, &campaigns).await;
        let cards = campaigns.into_iter().map(|campaign| {
            let joined = joins
                .as_ref()
                .filter(|_| campaign.counts_joins())
                .map(|joins| joins.get(&campaign.id).copied().unwrap_or(0));
            campaign.shown(joined, &zone)
        });
        page.campaigns = Some(cards.collect());
    }
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "campaigns",
        &page,
    ))
}
