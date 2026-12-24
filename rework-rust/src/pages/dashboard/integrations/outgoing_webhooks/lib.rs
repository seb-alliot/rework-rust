//! `/dashboard/{guild_id}/webhooks`: where the server's events are sent, and
//! what became of each delivery; `…/webhooks/{webhook_id}`: one of them. Htmx asks the
//! same addresses for a window: a form (`?new=1`, `?edit=1`) or a delivery
//! (`?delivery=`). A secret is only in the window its button asked for.
mod bot_answers;
mod deliveries;
mod form;
mod opened_webhook;
mod page_texts;
mod routes;
mod writes;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json, *},
};

use base::common::web::response::Failure;
use bot_answers::Answer;
use deliveries::{OUTCOMES, Sent};
use form::Form;
use guild_outgoing_webhooks as hooks;
use opened_webhook::{CHECK_OF_SIGNATURE, Open, Row};
use page_texts::{TEXTS, WINDOW_TEXTS};
use pages_core::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};

pub use routes::routes;
pub use writes::{create, remove, reveal, rotate, save, send_again, switch, test};

const TEMPLATE: &str = "pages/dashboard/integrations/outgoing_webhooks.html";

/// What the links and the forms change, for htmx.
const PART: &str = "pages/dashboard/integrations/_outgoing_webhooks_content.html";

/// More lines of the log, for htmx.
const MORE: &str = "pages/dashboard/integrations/_webhook_deliveries.html";

/// What opens over the page, for htmx.
const WINDOW: &str = "pages/dashboard/integrations/_webhook_window.html";

/// What they read the page under.
const NAME: &str = "webhooks";

/// What the windows read theirs under.
const WINDOW_NAME: &str = "window";

const PATH: &str = "/webhooks";

/// Listens to every event, those added later too.
const EVERY_EVENT: &str = "*";

/// What the address asks for.
#[derive(Default)]
struct Asked {
    id: Option<String>,
    new: bool,
    edit: bool,
    /// One of `OUTCOMES`.
    status: Option<String>,
    cursor: Option<String>,
    delivery: Option<String>,
}

impl Asked {
    fn by(request: &Page) -> Self {
        let named = |name: &str| request.get_query(name).map(str::to_string);
        let is_known = |status: &String| OUTCOMES.iter().any(|(name, ..)| name == status);
        Self {
            // The buttons of a webhook name it in their own address.
            id: request
                .get_path("webhook_id")
                .map(str::to_string)
                .or_else(|| named("id")),
            new: named("new").is_some(),
            edit: named("edit").is_some(),
            status: named("status").filter(is_known),
            cursor: named("cursor"),
            delivery: named("delivery"),
        }
    }

    /// The address of the webhook, its log filtered as it is.
    fn address(&self, page: &str) -> String {
        let Some(id) = &self.id else {
            return page.to_string();
        };
        let here = format!("{page}/{}", urlencoding::encode(id));
        filtered(&here, self.status.as_deref())
    }

    fn is_window(&self) -> bool {
        self.new || self.edit || self.delivery.is_some()
    }
}

/// The address of a webhook, its log showing the deliveries of `status`.
fn filtered(hook: &str, status: Option<&str>) -> String {
    match status {
        Some(status) => address_with(hook, "status", status),
        None => hook.to_string(),
    }
}

/// `address`, which also asks for `name`.
fn address_with(address: &str, name: &str, value: &str) -> String {
    let sign = if address.contains('?') { '&' } else { '?' };
    format!("{address}{sign}{name}={value}")
}

/// The secret of a webhook, for the one who asked to see it.
#[derive(Serialize)]
struct Shown {
    secret: String,
    is_new: bool,
}

/// What `pages/dashboard/integrations/_outgoing_webhooks_content.html` shows: a webhook
/// or the list.
#[derive(Serialize)]
struct WebhooksPage {
    may_manage: bool,
    address: String,
    is_missing: bool,
    /// Why no other can be added.
    full: Option<String>,
    /// What opens with it: the secret of a webhook just made.
    window: Option<Window>,
    /// The delivery that was open is sent again.
    closes_window: bool,
    open: Option<Open>,
    list: Vec<Row>,
    count: String,
    schedule: String,
    signature_check: &'static str,
    text: Texts,
}

/// What `pages/dashboard/integrations/_webhook_window.html` shows: one of the three.
#[derive(Serialize)]
struct Window {
    form: Option<Form>,
    secret: Option<Shown>,
    delivery: Option<Sent>,
    text: Texts,
}

pub async fn webhooks(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked::by(&request);
    // The others may not even read them.
    if is_from_htmx(&request.headers) && visit.member.access.can_manage_settings() {
        if asked.cursor.is_some() {
            return more_deliveries(&engine, &visit, request, &asked).await;
        }
        if asked.is_window() {
            return asked_window(&engine, &visit, request, &asked).await;
        }
    }
    show(&engine, &visit, request, &asked, None).await
}

/// The page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    shown: Option<Shown>,
) -> Result<Response, Failure> {
    let Some((shell, mut page)) = load(engine, visit, asked, shown).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_part = is_from_htmx(&request.headers);
    page.closes_window = is_part && asked.delivery.is_some();
    let (template, shell) = if is_part {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, NAME, &page))
}

/// The form or the delivery `asked` for, over the page.
async fn asked_window(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let answer: Answer =
        serde_json::from_value(hooks::all_webhooks(&engine.db, visit.guild_id()).await?)?;
    let page = link_to(visit.guild_id(), PATH);
    let hook = answer
        .webhooks
        .iter()
        .find(|hook| Some(&hook.id) == asked.id.as_ref());
    let window = match (hook, asked.delivery.as_deref()) {
        (Some(hook), Some(delivery)) => {
            let missing = || {
                let why = text("owh_deliveries_error");
                Failure::refused(StatusCode::NOT_FOUND, &why)
            };
            let sent = hook.sent(engine, visit, asked, &page, delivery).await?;
            Window::of_delivery(sent.ok_or_else(missing)?)
        }
        (Some(hook), None) => {
            Window::of_form(Form::of(Some(hook), &answer.catalog, asked.address(&page)))
        }
        (None, _) if asked.id.is_some() => {
            let why = text("owh_not_found");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
        }
        (None, _) => match answer.full() {
            Some(why) => return Err(Failure::refused(StatusCode::BAD_REQUEST, &why)),
            None => Window::of_form(Form::of(None, &answer.catalog, page)),
        },
    };
    Ok(show_window(request, &window))
}

fn show_window(request: Page, window: &Window) -> Response {
    render_page(request, WINDOW, None, WINDOW_NAME, window)
}

/// The lines of the log after those shown.
async fn more_deliveries(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let answer: Answer =
        serde_json::from_value(hooks::all_webhooks(&engine.db, visit.guild_id()).await?)?;
    let hook = answer
        .webhooks
        .iter()
        .find(|hook| Some(&hook.id) == asked.id.as_ref());
    let Some(hook) = hook else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = visit.timezone(engine).await?;
    let address = asked.address(&link_to(visit.guild_id(), PATH));
    let log = hook.log(engine, asked, &address, &zone).await?;
    Ok(render_page(request, MORE, None, "log", &log))
}

/// `None` for a server the database doesn't know.
async fn load(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
    shown: Option<Shown>,
) -> Result<Option<(Shell, WebhooksPage)>, Failure> {
    let id = visit.guild_id();
    let may_manage = visit.member.access.can_manage_settings();
    let (shell, answer, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        async {
            // The others may not even read them.
            if !may_manage {
                return Ok(None);
            }
            let answer = hooks::all_webhooks(&engine.db, id).await?;
            Ok::<_, Failure>(Some(serde_json::from_value::<Answer>(answer)?))
        },
        visit.timezone(engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(None);
    };
    let (answer, zone) = (answer?, zone?);
    let mut page = WebhooksPage {
        may_manage,
        is_missing: false,
        full: None,
        window: shown.map(Window::of_secret),
        closes_window: false,
        open: None,
        list: Vec::new(),
        count: String::new(),
        schedule: String::new(),
        signature_check: CHECK_OF_SIGNATURE,
        text: texts(TEXTS),
        address: link_to(id, PATH),
    };
    if let Some(answer) = answer {
        page.count = text_with(
            "owh_list_desc",
            &[
                ("count", &answer.webhooks.len().to_string()),
                ("max", &answer.limits.max_webhooks.to_string()),
            ],
        );
        page.schedule = text_with(
            "owh_retry_rule_schedule",
            &[("attempts", &answer.limits.max_attempts.to_string())],
        );
        page.full = answer.full();
        let open = asked
            .id
            .as_ref()
            .and_then(|asked| answer.webhooks.iter().find(|hook| hook.id == *asked));
        page.is_missing = asked.id.is_some() && open.is_none();
        match open {
            Some(hook) => {
                let opened = hook
                    .opened(engine, asked, &answer.limits, &page.address, &zone)
                    .await?;
                page.open = Some(opened);
            }
            None => {
                page.list = answer
                    .webhooks
                    .iter()
                    .map(|hook| hook.row(&page.address))
                    .collect();
            }
        }
    }
    Ok(Some((shell, page)))
}

impl Window {
    fn empty() -> Self {
        Self {
            form: None,
            secret: None,
            delivery: None,
            text: texts(WINDOW_TEXTS),
        }
    }

    fn of_form(form: Form) -> Self {
        Self {
            form: Some(form),
            ..Self::empty()
        }
    }

    fn of_secret(secret: Shown) -> Self {
        Self {
            secret: Some(secret),
            ..Self::empty()
        }
    }

    fn of_delivery(delivery: Sent) -> Self {
        Self {
            delivery: Some(delivery),
            ..Self::empty()
        }
    }
}
