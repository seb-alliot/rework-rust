//! `/dashboard/{guild_id}/security/aegis`: Kotbo × AegisAI, as `Aegis.svelte`
//! and `AegisPanel.svelte`. Its switch and the state of the API, then three
//! parts by address (`?sub=`): the settings, the detections to review, the
//! modules drawn from it. Its settings are AutoMod's to change.
mod page_content;
mod review;
mod routes;
mod scale;
mod settings;
mod texts;
mod topics;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use self::{
    review::Review,
    settings::Settings,
    writes::{Tested, sent_field},
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    security::answers::blank,
    visit::member_visit::{Visit, render_page},
};
use guild_automod::formulaires::AegisSettings;
use guild_core::modules::plan::FREE;
use page_content::{Content, Shown, content};
use page_settings_cards::Config;
use scale::{Scale, zone_of};
use tools::{
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

pub use self::writes::{change_state, decide_detection, save_settings, test_sentence};
pub use routes::routes;
pub use scale::{emotion_label, points};
pub use topics::topic_label;

const TEMPLATE: &str = "pages/dashboard/security/aegis.html";

/// What is under the header of the page, which its tabs and its forms bring back.
const PARTS: &str = "pages/dashboard/security/_aegis.html";

const PATH: &str = "/security/aegis";

const MODULE: &str = "automod";

/// `?sub=settings|review|modules`; in the review, `status` (`ALL` for every
/// one) and `pages`, the pages of detections shown.
#[derive(Deserialize, Default)]
pub struct Asked {
    sub: Option<String>,
    status: Option<String>,
    pages: Option<u32>,
}

impl Asked {
    /// The same as a button of the page sends it back.
    fn sent(request: &Page) -> Self {
        let sent = |name: &str| Some(sent_field(request, name)).filter(|value| !value.is_empty());
        Self {
            sub: sent("sub").map(str::to_string),
            status: sent("status").map(str::to_string),
            pages: sent("pages").and_then(|pages| pages.parse().ok()),
        }
    }

    /// The address of the page with it, its names being checked where they are read.
    fn address(&self, guild_id: &str) -> String {
        let here = link_to(guild_id, PATH);
        let sub = self.sub.as_deref().unwrap_or_default();
        let sub = urlencoding::encode(sub);
        match &self.status {
            Some(status) => {
                let status = urlencoding::encode(status);
                format!("{here}?sub={sub}&status={status}")
            }
            None => format!("{here}?sub={sub}"),
        }
    }
}

/// `/aegis`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    #[serde(default)]
    config: Config,
    #[serde(default)]
    pending_count: u64,
    #[serde(default)]
    status: Status,
    #[serde(default)]
    can_edit: bool,
    #[serde(default)]
    can_review: bool,
}

impl Answer {
    /// The settings, with the usual value of those the bot leaves out.
    fn take_config(&mut self) -> Config {
        let mut config = settings::defaults();
        config.extend(
            std::mem::take(&mut self.config)
                .into_iter()
                .filter(|(name, value)| !value.is_null() || name == "trainingConsent"),
        );
        config
    }
}

#[derive(Deserialize, Default)]
struct Status {
    #[serde(default)]
    api: Api,
    queue: Option<Queue>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct Api {
    #[serde(default)]
    configured: bool,
    #[serde(default)]
    circuit: String,
    open_until: Option<i64>,
    latency_p50_ms: Option<f64>,
}

#[derive(Deserialize)]
struct Queue {
    #[serde(default)]
    depth: u64,
    #[serde(default)]
    concurrency: u64,
}

/// What `pages/dashboard/security/aegis.html` shows.
#[derive(Serialize)]
struct AegisPage {
    is_off: bool,
    module: PageModule,
    /// Free servers: the AI reviews only, the page says what's missing.
    on_free_plan: bool,
    plans: String,
    /// The page, where its forms are sent.
    here: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: &'static Texts,
}

pub async fn aegis(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked, None).await
}

/// The page, or its parts for htmx.
fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    asked: Asked,
    tested: Option<Tested>,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let (shell, answer) = tokio::join!(
            page_frame::load(engine, &visit.member, PATH),
            visit.ask_bot::<Answer>("/aegis"),
        );
        let Some((shell, state)) = shell? else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let id = visit.guild_id();
        let content = match answer {
            None => None,
            Some(mut answer) => {
                let sub = match asked.sub.as_deref() {
                    Some("review") => "review",
                    Some("modules") => "modules",
                    Some(_) => "settings",
                    None if answer.pending_count > 0 => "review",
                    None => "settings",
                };
                let config = answer.take_config();
                let shown = match sub {
                    "settings" => Shown::Settings(Box::new(Settings::load(visit, &config).await)),
                    "review" => {
                        let zone = visit.timezone(engine).await?;
                        Shown::Review(
                            Review::load(
                                visit,
                                &MemberFiles::of(visit, &state),
                                &zone,
                                asked.status.as_deref(),
                                asked.pages.unwrap_or(1).clamp(1, 10),
                                &config,
                                answer.can_review,
                            )
                            .await,
                        )
                    }
                    _ => Shown::Modules(settings::load_modules(visit, &config).await),
                };
                Some(Content {
                    tested,
                    ..content(&config, &answer, sub, shown, id)
                })
            }
        };
        let page = AegisPage {
            is_off: state.is_off(MODULE),
            module: PageModule::of(&state, id, MODULE, PATH),
            on_free_plan: state.plan == FREE,
            plans: link_to(id, "/billing"),
            here: link_to(id, PATH),
            content,
            text: kept_texts(texts::TEXTS),
        };
        let form = blank::<AegisSettings>(&request, AegisSettings::NAME);
        request.context.insert("aegis_form", &form);
        let (template, shell) = if is_from_htmx(&request.headers) {
            (PARTS, None)
        } else {
            (TEMPLATE, Some(&shell))
        };
        Ok(render_page(request, template, shell, "aegis", &page))
    })
}
