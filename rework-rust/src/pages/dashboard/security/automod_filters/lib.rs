//! `/dashboard/{guild_id}/security/filters/{tab}`: the filters of `/automod`, as
//! `AutoMod.svelte`. The bot's filters are at the address of the filters
//! themselves; `discord`, `security` and `exceptions` are the other tabs that
//! save `/automod`. The tabs of other pages are their own (`filter_tabs.rs`).
mod cards;
mod routes;
mod texts;

pub use routes::routes;
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use self::cards::{Offered, Tab};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    security::{
        answers::{blank, from_bot, show_page_again},
        filter_tabs::{FILTERS, filter_page, filter_tabs},
    },
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        server_choices,
    },
};
use forms_settings_cards::CardSettings;
use guild_automod as automod;
use page_settings_cards::{self as settings_cards, Config, read_sent};
use tools::{
    answers::route_answers::read_answer,
    figures::measures::PageTab,
    forms::{
        form_choices::with_missing_ids,
        htmx_forms::{is_from_htmx, refused, saved_form, saying_failed},
        htmx_places::page_again,
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/automod_filters.html";
/// What is under the tabs of the page, which its form brings back.
const PARTS: &str = "pages/dashboard/security/_automod_filters.html";
const MODULE: &str = "automod";

/// `/automod`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    config: Config,
    #[serde(default)]
    is_owner: bool,
}

/// What `pages/dashboard/security/automod_filters.html` shows.
#[derive(Serialize)]
struct FiltersPage {
    is_off: bool,
    module: PageModule,
    tabs: Vec<PageTab>,
    /// This tab, where its form is sent.
    here: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Tab>,
    text: &'static Texts,
}

/// The tab the address names: `None` for one that doesn't exist.
fn tab_of(request: &Page) -> Option<&'static str> {
    match request.get_path("tab") {
        None => Some(""),
        Some("discord") => Some("discord"),
        Some("security") => Some("security"),
        Some("exceptions") => Some("exceptions"),
        Some(_) => None,
    }
}

pub async fn automod_filters(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    match tab_of(&request) {
        Some(tab) => show(&engine, &visit, request, tab).await,
        None => Ok(StatusCode::NOT_FOUND.into_response()),
    }
}

/// `POST` on a tab: the bot saves the filters, and copies them to Discord's
/// AutoMod.
pub async fn save_filters(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(tab) = tab_of(&request) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let page = filter_page(visit.guild_id(), tab);
    let answer = match save_tab(&visit, &request, tab).await {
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
        return Ok(show_page_again(&request, Some("am_toast_saved"), &page).await);
    }
    let parts = show(&engine, &visit, request, tab).await?;
    Ok(match warning {
        Some(warning) => saying_failed(parts, warning),
        None => saved_form(parts),
    })
}

async fn save_tab(visit: &Visit, request: &Page, tab: &str) -> Result<Value, Failure> {
    let Some(shown) = tab_shown(visit, tab).await else {
        let why = text("arx_config_unavailable");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let cards = shown.columns.iter().flatten().chain(&shown.below);
    let sent = read_sent(request, cards, Vec::new()).await?;
    visit
        .send_to_bot(Method::PATCH, "/automod", &Value::Object(sent))
        .await
        .map_err(from_bot)
}

/// The page, or its form for htmx.
fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    tab: &str,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let (shell, content) = tokio::join!(
            page_frame::load_asked(engine, &visit.member, FILTERS, &request.headers),
            tab_shown(visit, tab),
        );
        let Some((shell, state)) = shell? else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let id = visit.guild_id();
        let page = FiltersPage {
            is_off: state.is_off(MODULE),
            module: PageModule::of(&state, id, MODULE, FILTERS),
            tabs: filter_tabs(id, tab),
            here: filter_page(id, tab),
            may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
            content,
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
            "filters",
            &page,
        ))
    })
}

/// The cards of `tab`; `None` when the filters can't be read.
fn tab_shown(visit: &Visit, tab: &str) -> impl Future<Output = Option<Tab>> {
    Box::pin(async move {
        let (answer, channels, places, roles) = tokio::join!(
            read_answer::<Answer>(automod::filters::read(visit.engine(), visit.member.clone())),
            server_choices::text_channels(visit),
            server_choices::categories_and_channels(visit),
            server_choices::roles(visit),
        );
        let Answer { config, is_owner } = answer?;
        let id = visit.guild_id();
        let notified = config
            .get("adminLockNotifyChannelId")
            .and_then(Value::as_str);
        let channels = with_missing_ids(channels.unwrap_or_default(), notified.into_iter(), "");
        let offered = Offered {
            channels: &channels,
            places: places.as_deref().unwrap_or_default(),
            roles: roles.as_deref().unwrap_or_default(),
            is_owner,
            simulator: link_to(id, "/security/filters/simulator"),
            admin_requests: link_to(id, "/security/sanctions/admin-approval"),
            anti_raid: link_to(id, "/security/anti-raid"),
        };
        let mut shown = match tab {
            "discord" => cards::discord(&config, &offered),
            "security" => cards::security(&config, &offered),
            "exceptions" => cards::exceptions(&config, &offered),
            _ => cards::bot(&config, &offered),
        };
        for column in shown.cards() {
            settings_cards::settle_visible_parts(column, &config);
        }
        Some(shown)
    })
}
