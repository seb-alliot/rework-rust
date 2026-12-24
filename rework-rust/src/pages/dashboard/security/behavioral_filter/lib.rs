//! `/dashboard/{guild_id}/security/filters/behavioral`: the behavioral detection
//! of spam (`/raid-protection/spam`), as `AntiSpamPanel.svelte`: its settings,
//! what its thresholds would have done over 14 days, and the detections to judge.
mod review;
mod routes;
mod settings_parts;
mod texts;
mod tiers;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use self::review::{Review, Sample};
use base::common::web::response::Failure;
use formulaires::security::CardSettings;
use guild_core::access::Own;
use guild_raid_protection::spam::{spam_samples, spam_settings};
use page_settings_cards::{self as settings_cards, Card, Config};
use pages_core::dashboard::{
    layout::page_frame,
    security::{
        answers::blank,
        filter_tabs::{FILTERS, filter_page, filter_tabs},
    },
    shared::{
        answers::route_answers::{query_in, read_answer},
        figures::measures::PageTab,
        forms::{
            form_choices::{self, with_missing_choices},
            htmx_forms::is_from_htmx,
        },
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, texts},
    },
};
use settings_parts::{activation, defaults, exemptions, signals, whole_number_in};
use tiers::{Tiers, tiers};
use writes::{judge_detection, save_settings};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/security/behavioral_filter.html";

/// What is under the tabs of the page, which its forms bring back.
const PARTS: &str = "pages/dashboard/security/_behavioral_filter.html";

const TAB: &str = "behavioral";

const MODULE: &str = "raid_protection";

/// The days the thresholds are measured on.
const DAYS: u32 = 14;

/// Never reached: a score goes up to 100.
const HIGHEST_THRESHOLD: i64 = 101;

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
    signals: Vec<SignalUse>,
    #[serde(default)]
    labels_needed: u64,
}

#[derive(Deserialize)]
struct Band {
    from: i64,
    to: i64,
    count: u64,
}

#[derive(Deserialize)]
struct SignalUse {
    #[serde(rename = "type")]
    kind: String,
    count: u64,
    weight: f64,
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
    modules: String,
    tabs: Vec<PageTab>,
    /// This page, where its forms are sent.
    here: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    activation: Card,
    tiers: Tiers,
    signals: Card,
    exemptions: Card,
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
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    pending_only: bool,
) -> Result<Response, Failure> {
    let (shell, content) = tokio::join!(
        page_frame::load(engine, &visit.member, FILTERS),
        Content::of(visit, pending_only, true),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let page = BehavioralPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        here: filter_page(id, TAB),
        may_manage,
        content,
        text: texts(texts::TEXTS),
    };
    let form = blank::<CardSettings>(&request, CardSettings::NAME);
    request.context.insert("cards_form", &form);
    let is_parts = is_from_htmx(&request.headers) && page.content.is_some();
    let (template, shell) = if is_parts {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "behavioral", &page))
}

impl Content {
    /// `None` when the settings can't be read. `with_samples`: with the
    /// detections, that a write has no use for.
    async fn of(visit: &Visit, pending_only: bool, with_samples: bool) -> Option<Self> {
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
            form_choices::text_channels(visit),
            form_choices::categories_and_channels(visit),
            form_choices::roles(visit),
        );
        let answer = answer?;
        let mut config = defaults();
        let config_saved = answer.config.unwrap_or_default().into_iter();
        config.extend(config_saved.filter(|(_, value)| !value.is_null()));
        let alert = config
            .get("alertChannelId")
            .and_then(Value::as_str)
            .map(str::to_string);
        let channels = with_missing_choices(channels.unwrap_or_default(), &[&alert], "");
        let stats = answer.stats;
        let mut activation = activation(&config, &channels);
        settings_cards::settle_visible_parts(std::slice::from_mut(&mut activation), &config);
        Some(Self {
            activation,
            tiers: tiers(&config, stats.as_ref()),
            signals: signals(&config, stats.as_ref()),
            exemptions: exemptions(
                &config,
                places.as_deref().unwrap_or_default(),
                roles.as_deref().unwrap_or_default(),
            ),
            review: Review::of(
                samples.map(|answer| answer.samples).unwrap_or_default(),
                pending_only,
                stats.as_ref().map_or(0, |stats| stats.labels_needed),
                &config,
                &channels,
            ),
        })
    }
}
