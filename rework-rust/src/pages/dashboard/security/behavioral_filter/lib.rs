//! `/dashboard/{guild_id}/security/filters/behavioral`: the behavioral detection
//! of spam (`/raid-protection/spam`), as `AntiSpamPanel.svelte`: a menu with a
//! screen by kind of spam, what follows, and the detections to judge.
mod panel;
mod review;
mod routes;
mod texts;
mod tiers;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use self::{
    panel::{Offered, Panel, defaults, whole_number_in},
    review::{Review, Sample},
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    security::{
        answers::blank,
        filter_tabs::{FILTERS, filter_page, filter_tabs},
    },
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use forms_settings_cards::CardSettings;
use guild_core::access::Own;
use guild_raid_protection::spam::{spam_samples, spam_settings};
use page_settings_cards::Config;
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::PageTab,
    forms::{form_choices::with_missing_ids, htmx_places::page_again},
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};
use writes::{judge_detection, save_settings};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/behavioral_filter.html";

/// What is under the tabs of the page, which its forms bring back.
const PARTS: &str = "pages/dashboard/security/_behavioral_filter.html";

const TAB: &str = "behavioral";

const MODULE: &str = "raid_protection";

/// The days the thresholds are measured on.
const DAYS: u32 = 14;

/// `?shown=1` with no `pending`: every detection, not only those to judge.
#[derive(Deserialize, Default)]
pub struct Asked {
    pending: Option<String>,
    shown: Option<String>,
}

impl Asked {
    fn is_pending_only(&self) -> bool {
        self.shown.is_none() || self.pending.is_some()
    }
}

/// The same for a form of the page, sent with the filter of the detections.
fn is_pending_only(request: &Page) -> bool {
    let sent = |name| {
        let sent = request.prisme.checked_data();
        sent.is_some_and(|sent| sent.contains_key(name))
    };
    !sent("shown") || sent("pending")
}

/// `/raid-protection/spam?days=14`.
#[derive(Deserialize)]
struct Answer {
    /// `None` until they are saved.
    config: Option<Config>,
    stats: Option<Stats>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    #[serde(default)]
    total: u64,
    #[serde(default)]
    histogram: Vec<Band>,
    #[serde(default)]
    pending_decision: u64,
    #[serde(default)]
    labels_needed: u64,
}

#[derive(Deserialize)]
struct Band {
    from: i64,
    to: i64,
    count: u64,
}

/// `/raid-protection/spam/samples`.
#[derive(Deserialize)]
struct Samples {
    #[serde(default)]
    samples: Vec<Sample>,
}

/// What `pages/dashboard/security/behavioral_filter.html` shows.
#[derive(Serialize)]
struct BehavioralPage {
    is_off: bool,
    module: PageModule,
    tabs: Vec<PageTab>,
    /// This page, where its forms are sent.
    here: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Content {
    panel: Panel,
    review: Review,
}

pub async fn behavioral_filter(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked.is_pending_only()).await
}

/// The page, or its parts for htmx.
fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    pending_only: bool,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let (shell, mut content) = tokio::join!(
            page_frame::load_asked(engine, &visit.member, FILTERS, &request.headers),
            Content::of(visit, pending_only, true),
        );
        let Some((shell, state)) = shell? else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let id = visit.guild_id();
        let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
        if let Some(content) = &mut content {
            content.panel.may_manage = may_manage;
        }
        let page = BehavioralPage {
            is_off: state.is_off(MODULE),
            module: PageModule::of(&state, id, MODULE, FILTERS),
            tabs: filter_tabs(id, TAB),
            here: filter_page(id, TAB),
            may_manage,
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
            "behavioral",
            &page,
        ))
    })
}

impl Content {
    /// `None` when the settings can't be read. `with_samples`: with the
    /// detections, that a write has no use for.
    fn of(
        visit: &Visit,
        pending_only: bool,
        with_samples: bool,
    ) -> impl Future<Output = Option<Self>> {
        Box::pin(async move {
            let samples_path = if pending_only {
                "/raid-protection/spam/samples?pending=1"
            } else {
                "/raid-protection/spam/samples"
            };
            let settings_path = format!("/raid-protection/spam?days={DAYS}");
            let samples = async {
                if !with_samples {
                    return None;
                }
                read_answer::<Samples>(async {
                    spam_samples::read(
                        visit.engine(),
                        Own(visit.member.clone()),
                        query_in(samples_path)?,
                    )
                    .await
                })
                .await
            };
            let (answer, samples, channels, places, roles) = tokio::join!(
                read_answer::<Answer>(async {
                    spam_settings::read(
                        visit.engine(),
                        Own(visit.member.clone()),
                        query_in(&settings_path)?,
                    )
                    .await
                }),
                samples,
                server_choices::text_channels(visit),
                server_choices::categories_and_channels(visit),
                server_choices::roles(visit),
            );
            let answer = answer?;
            let mut config = defaults();
            let config_saved = answer.config.unwrap_or_default().into_iter();
            config.extend(config_saved.filter(|(_, value)| !value.is_null()));
            let alert = config.get("alertChannelId").and_then(Value::as_str);
            let channels = with_missing_ids(channels.unwrap_or_default(), alert.into_iter(), "");
            let stats = answer.stats;
            let review = Review::of(
                samples.map(|answer| answer.samples).unwrap_or_default(),
                pending_only,
                stats.as_ref().map_or(0, |stats| stats.labels_needed),
                &config,
                &channels,
            );
            let offered = Offered {
                channels,
                roles: roles.unwrap_or_default(),
                places: places.unwrap_or_default(),
            };
            Some(Self {
                panel: Panel::of(visit.guild_id(), config, offered, stats.as_ref()),
                review,
            })
        })
    }
}
