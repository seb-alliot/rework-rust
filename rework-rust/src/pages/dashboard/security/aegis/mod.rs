//! `/dashboard/{guild_id}/security/aegis`: Kotbo × AegisAI, as `Aegis.svelte`
//! and `AegisPanel.svelte`. Its switch and the state of the API, then three
//! parts by address (`?sub=`): the settings, the detections to review, the
//! modules drawn from it. Its settings are AutoMod's to change.
mod review;
mod settings;
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

pub use self::writes::{change_state, decide_detection, save_settings, test_sentence};

use self::{
    review::Review,
    settings::Settings,
    writes::{Tested, sent},
};
use super::{
    answers::blank,
    settings_cards::{self, Card, Config},
};
use crate::common::response::Failure;
use crate::formulaires::security::CardSettings;
use crate::guild::modules::plan::FREE;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::is_from_htmx,
        measures::CountedTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        shown_members::MemberFiles,
        translated_texts::{Texts, text, text_with, texts},
    },
};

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
        let sent = |name: &str| Some(sent(request, name)).filter(|value| !value.is_empty());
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
    modules: String,
    /// Free servers: the AI reviews only, the page says what's missing.
    on_free_plan: bool,
    plans: String,
    /// The page, where its forms are sent.
    here: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    enabled: bool,
    may_edit: bool,
    may_review: bool,
    configured: bool,
    /// Never asked whether the messages may train the model: turning it on asks.
    asks_consent: bool,
    /// `yes`, `no`, or empty while never asked.
    consent: &'static str,
    /// `ok`, `open` or `off`.
    api_tone: &'static str,
    api_label: String,
    /// Empty while it is off.
    queue: String,
    tabs: Vec<CountedTab>,
    sub: &'static str,
    settings: Option<Settings>,
    review: Option<Review>,
    modules: Vec<Card>,
    /// `None` until a sentence is tried.
    tested: Option<Tested>,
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
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    asked: Asked,
    tested: Option<Tested>,
) -> Result<Response, Failure> {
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
        modules: link_to(id, "/modules"),
        on_free_plan: state.plan == FREE,
        plans: link_to(id, "/billing"),
        here: link_to(id, PATH),
        content,
        text: texts(texts::TEXTS),
    };
    let form = blank::<CardSettings>(&request, CardSettings::NAME);
    request.context.insert("cards_form", &form);
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "aegis", &page))
}

enum Shown {
    Settings(Box<Settings>),
    Review(Review),
    Modules(Vec<Card>),
}

fn content(config: &Config, answer: &Answer, sub: &'static str, shown: Shown, id: &str) -> Content {
    let api = &answer.status.api;
    let enabled = settings_cards::is_on(config, "enabled");
    let (api_tone, mut api_label) = if !api.configured {
        ("off", text("aegis_status_off"))
    } else if api.circuit == "open" {
        let now = chrono::Utc::now().timestamp_millis();
        let seconds = ((api.open_until.unwrap_or(now) - now) as f64 / 1000.0)
            .ceil()
            .max(1.0);
        (
            "open",
            text_with("aegis_status_open", &[("seconds", &seconds.to_string())]),
        )
    } else {
        ("ok", text("aegis_status_ok"))
    };
    if api_tone == "ok"
        && let Some(latency) = api.latency_p50_ms
    {
        api_label = format!(
            "{api_label} · {}",
            text_with(
                "aegis_status_latency",
                &[("ms", &latency.round().to_string())]
            )
        );
    }
    let queue = match (&answer.status.queue, enabled) {
        (Some(queue), true) => text_with(
            "aegis_queue",
            &[
                ("depth", &queue.depth.to_string()),
                ("concurrency", &queue.concurrency.to_string()),
            ],
        ),
        _ => String::new(),
    };
    let tab = |value: &str, label: &str, icon: &'static str, count: Option<String>| CountedTab {
        label: text(label),
        icon,
        href: format!("{}?sub={value}", link_to(id, PATH)),
        active: value == sub,
        count,
    };
    let pending = (answer.pending_count > 0).then(|| answer.pending_count.to_string());
    let (settings, review, modules) = match shown {
        Shown::Settings(settings) => (Some(*settings), None, Vec::new()),
        Shown::Review(review) => (None, Some(review), Vec::new()),
        Shown::Modules(modules) => (None, None, modules),
    };
    Content {
        enabled,
        may_edit: answer.can_edit,
        may_review: answer.can_review,
        configured: api.configured,
        asks_consent: config.get("trainingConsent").is_none_or(Value::is_null),
        consent: match config.get("trainingConsent").and_then(Value::as_bool) {
            Some(true) => "yes",
            Some(false) => "no",
            None => "",
        },
        api_tone,
        api_label,
        queue,
        tabs: vec![
            tab("settings", "aegis_sub_settings", "settings", None),
            tab("review", "aegis_sub_review", "inbox", pending),
            tab("modules", "aegis_sub_modules", "activity", None),
        ],
        sub,
        settings,
        review,
        modules,
        tested: None,
    }
}

/// The scale of toxicity, as `components/aegis/scale.html` takes it.
#[derive(Serialize)]
pub struct Scale {
    review_width: i64,
    auto_width: i64,
    /// `-1`: no score placed on it.
    marker: i64,
    labels: Vec<ScaleLabel>,
    zone_labels: Vec<String>,
    aria_label: String,
}

#[derive(Serialize)]
struct ScaleLabel {
    position: f64,
    text: String,
}

/// The gap, in points, under which two labels would overlap.
const MIN_GAP: i64 = 8;

impl Scale {
    /// The same with a score placed on it.
    fn marked(self, points: i64) -> Self {
        Self {
            marker: points.clamp(0, 100),
            aria_label: format!("{}, {points}", self.aria_label),
            ..self
        }
    }

    pub fn of(review: i64, auto: i64) -> Self {
        let (r, a) = (review.clamp(0, 100), auto.clamp(0, 100));
        let mut labels = vec![ScaleLabel {
            position: 0.0,
            text: "0".into(),
        }];
        if a - r < MIN_GAP {
            labels.push(ScaleLabel {
                position: (r + a) as f64 / 2.0,
                text: format!("{review}–{auto}"),
            });
        } else {
            labels.push(ScaleLabel {
                position: r as f64,
                text: review.to_string(),
            });
            labels.push(ScaleLabel {
                position: a as f64,
                text: auto.to_string(),
            });
        }
        if 100 - a >= MIN_GAP {
            labels.push(ScaleLabel {
                position: 100.0,
                text: "100".into(),
            });
        }
        Self {
            review_width: r,
            auto_width: a,
            marker: -1,
            labels,
            zone_labels: vec![
                text("aegis_zone_none"),
                text("aegis_zone_review"),
                text("aegis_zone_auto"),
            ],
            aria_label: format!(
                "{} : {} {review}, {} {auto}",
                text("aegis_scale_label"),
                text("aegis_zone_review"),
                text("aegis_zone_auto")
            ),
        }
    }
}

/// `none`, `review` or `auto`: what a score of `points` leads to.
pub fn zone_of(points: i64, review: i64, auto: i64) -> &'static str {
    if points >= auto {
        "auto"
    } else if points >= review {
        "review"
    } else {
        "none"
    }
}

/// A score of 0 to 1, in points.
pub fn points(score: f64) -> i64 {
    (score * 100.0).round() as i64
}

/// The label of an emotion the bot names.
pub fn emotion_label(emotion: &str) -> String {
    match emotion {
        "joy" | "sad" | "anger" | "fear" | "surprise" | "neutral" => {
            text(&format!("aegis_emotion_{emotion}"))
        }
        _ => "—".into(),
    }
}
