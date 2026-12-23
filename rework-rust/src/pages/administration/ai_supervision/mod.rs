//! `/admin/ai`: the two modules that analyse what is posted, AegisAI and Kotbo
//! Vision, as `admin/AiSupervision.svelte`: whether they keep up, what they
//! detect and what awaits a decision.
mod answers;
mod gallery;
mod training;

use runique::prelude::*;

use self::{
    answers::{Aegis, Day, Domain, Images, Queue, Supervision, Training, Vision},
    gallery::{Gallery, Narrowed, source_named},
    training::TrainingCard,
};
use super::{
    console::Console,
    figures::{Bars, Fact, NOTHING, Ranked, StillFigure, ago, compact, share},
    server_sheet::{
        known,
        overview::{BLUE, DRAWINGS, Drawn, YELLOW, drawings, whole},
    },
    visit::Visit,
};
use crate::pages::dashboard::shared::{
    charts::Layer,
    local_dates::LocalDate,
    measures::PageTab,
    page_links::query_of,
    translated_texts::{Texts, counted, number, short_day, text, text_with, texts},
};

const TEMPLATE: &str = "pages/administration/ai_supervision.html";
const PATH: &str = "/admin/ai";
const PERIODS: [(&str, &str); 3] = [
    ("7", "an_period_7d"),
    ("30", "an_period_30d"),
    ("90", "an_period_90d"),
];
const USUAL_PERIOD: &str = "30";
const EMOTIONS: [(&str, &str); 6] = [
    ("joy", "aegis_emotion_joy"),
    ("neutral", "aegis_emotion_neutral"),
    ("surprise", "aegis_emotion_surprise"),
    ("sad", "aegis_emotion_sad"),
    ("anger", "aegis_emotion_anger"),
    ("fear", "aegis_emotion_fear"),
];
/// How many messages wait for each one analysed at once, before it is late.
const LATE_FROM: i64 = 20;
/// The share of failures that is too much, once there are a few.
const FAILING_FROM: f64 = 0.05;
const FEW_FAILURES: f64 = 5.0;

const TEXTS: &[&str] = &[
    "admin_aegis_sync_running",
    "admin_aegis_sync_started",
    "cns_ai_actions",
    "cns_ai_aegis",
    "cns_ai_aegis_figures",
    "cns_ai_by_day",
    "cns_ai_by_day_none",
    "cns_ai_climate",
    "cns_ai_climate_none",
    "cns_ai_gallery",
    "cns_ai_gallery_about",
    "cns_ai_gallery_none",
    "cns_ai_gallery_source",
    "cns_ai_gallery_thumbs",
    "cns_ai_image_allowed",
    "cns_ai_image_blocked",
    "cns_ai_image_blocks",
    "cns_ai_image_no_preview",
    "cns_ai_image_status",
    "cns_ai_kinds",
    "cns_ai_servers",
    "cns_ai_sources",
    "cns_ai_sources_about",
    "cns_ai_top_domains",
    "cns_ai_top_domains_none",
    "cns_ai_training",
    "cns_ai_training_about",
    "cns_ai_training_all",
    "cns_ai_training_none",
    "cns_ai_training_start",
    "cns_ai_vision",
    "cns_ai_vision_figures",
    "cns_drawing_label",
    "cns_period",
    "cns_refresh",
    "cns_retry",
    "cns_wrp_global",
    "common_close",
];

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    days: Option<String>,
    drawing: Option<String>,
    /// The catalogue was narrowed: `previews` is then said when it is on.
    narrowed: Option<String>,
    previews: Option<String>,
    source: String,
    /// A single part, which the page reads again by itself.
    only: Option<Part>,
}

/// What `ai_supervision.js` reads again from time to time.
#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Part {
    Figures,
    Training,
}

#[derive(Clone, Copy)]
struct Picked {
    days: &'static str,
    drawing: &'static str,
    narrowed: Narrowed,
}

/// What `pages/administration/ai_supervision.html` shows.
#[derive(Serialize)]
struct AiSupervision {
    failure: Option<String>,
    periods: Vec<PageTab>,
    days: &'static str,
    drawing: &'static str,
    queue: QueueState,
    aegis_figures: Vec<StillFigure>,
    drawings: Vec<PageTab>,
    charts: Vec<Drawn>,
    emotions_about: String,
    emotions: Vec<Emotion>,
    kinds: Bars,
    actions: Bars,
    servers: Bars,
    training: TrainingCard,
    vision_figures: Vec<StillFigure>,
    sources: Bars,
    domains: Vec<DomainRow>,
    gallery: Gallery,
    text: Texts,
}

/// Whether the messages are analysed as they come.
#[derive(Serialize)]
struct QueueState {
    label: String,
    tone: &'static str,
    is_alarming: bool,
    about: String,
    backend: String,
    facts: Vec<Fact>,
}

#[derive(Serialize)]
struct Emotion {
    label: String,
    width: f64,
    share: String,
}

#[derive(Serialize)]
struct DomainRow {
    domain: String,
    about: String,
    is_global: bool,
    hits: String,
}

pub async fn ai_supervision(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let picked = Picked::of(&asked);
    let figures_path = format!("/api/admin/insights/ai?days={}", picked.days);
    let images_path = picked.narrowed.path();
    let wants = |part| asked.only.is_none_or(|only| only == part);
    let (has_figures, has_training) = (wants(Part::Figures), wants(Part::Training));
    let (figures, training, images) = tokio::join!(
        async {
            if has_figures {
                Some(visit.ask_bot_or_say::<Supervision>(&figures_path).await)
            } else {
                None
            }
        },
        async {
            if has_training {
                let path = "/api/admin/aegis/training";
                visit.ask_bot_or_say::<Training>(path).await
            } else {
                Ok(Training::default())
            }
        },
        async {
            if asked.only.is_none() {
                visit.ask_bot::<Images>(&images_path).await
            } else {
                None
            }
        },
    );
    let (supervision, failure) = match figures {
        Some(Ok(read)) => (Some(read), None),
        Some(Err(why)) => (None, Some(why)),
        None => (None, None),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_ai_desc"));
    let page = AiSupervision {
        training: TrainingCard::of(training),
        gallery: Gallery::of(images, picked.narrowed),
        ..AiSupervision::of(supervision, failure, picked)
    };
    visit.show(TEMPLATE, &console, "supervision", &page).await
}

impl Picked {
    fn of(asked: &Asked) -> Self {
        let with_preview = asked.narrowed.is_none() || asked.previews.is_some();
        Self {
            days: known(&PERIODS, asked.days.as_deref(), USUAL_PERIOD),
            drawing: known(&DRAWINGS, asked.drawing.as_deref(), DRAWINGS[0].0),
            narrowed: Narrowed::of(with_preview, &asked.source),
        }
    }

    fn link(self) -> String {
        query_of(&[
            ("days", self.days),
            ("drawing", self.drawing),
            ("narrowed", "1"),
            (
                "previews",
                if self.narrowed.with_preview { "1" } else { "" },
            ),
            ("source", self.narrowed.source),
        ])
    }
}

/// What was counted by name, the most first.
fn ranked(counts: &HashMap<String, f64>, named: fn(&str) -> String, empty: &str) -> Bars {
    let mut counts: Vec<(&String, f64)> = counts.iter().map(|(name, n)| (name, *n)).collect();
    counts.sort_by(|one, other| other.1.total_cmp(&one.1).then_with(|| one.0.cmp(other.0)));
    let items = counts
        .into_iter()
        .map(|(name, count)| Ranked::new(named(name), count))
        .collect();
    Bars::written(items, empty, 10, compact)
}

fn kind_named(kind: &str) -> String {
    let name = match kind {
        "TOXIC" => "cns_kind_toxic",
        "HARASSMENT" => "cns_kind_harassment",
        "CONFLICT" => "cns_kind_conflict",
        "DISTRESS" => "cns_kind_distress",
        other => return other.to_string(),
    };
    text(name)
}

fn action_named(action: &str) -> String {
    let name = match action {
        "NONE" => "cns_ai_action_none",
        "REVIEW" => "cns_ai_action_review",
        "DELETE" => "cns_ai_action_delete",
        "WARN" => "cns_ai_action_warn",
        "TIMEOUT" => "cns_ai_action_timeout",
        "SLOWMODE" => "cns_ai_action_slowmode",
        "NICKNAME_RESET" => "cns_ai_action_nickname",
        "ALERT" => "cns_ai_action_alert",
        other => return other.to_string(),
    };
    text(name)
}

impl AiSupervision {
    fn of(read: Option<Supervision>, failure: Option<String>, picked: Picked) -> Self {
        let aegis_figures = aegis_figures(read.as_ref().map(|read| &read.aegis));
        let vision_figures = vision_figures(read.as_ref().map(|read| &read.vision));
        let queue = QueueState::of(read.as_ref().map(|read| &read.aegis));
        let Supervision { aegis, vision } = read.unwrap_or_default();
        let of_emotions = aegis.emotions.get("analyzed").copied().unwrap_or_default();
        Self {
            failure,
            periods: PERIODS
                .iter()
                .map(|(days, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: Picked { days, ..picked }.link(),
                    active: *days == picked.days,
                })
                .collect(),
            days: picked.days,
            drawing: picked.drawing,
            queue,
            aegis_figures,
            drawings: drawings(picked.drawing, |drawing| {
                Picked { drawing, ..picked }.link()
            }),
            charts: drawn(&aegis.series, picked.drawing),
            emotions_about: if of_emotions > 0.0 {
                text_with("cns_ai_climate_about", &[("n", &compact(of_emotions))])
            } else {
                String::new()
            },
            emotions: if of_emotions > 0.0 {
                emotions(&aegis.emotions, of_emotions)
            } else {
                Vec::new()
            },
            kinds: ranked(&aegis.kinds, kind_named, "cns_ai_kinds_none"),
            actions: ranked(&aegis.actions, action_named, "cns_ai_actions_none"),
            servers: servers(&aegis),
            training: TrainingCard::of(Ok(Training::default())),
            vision_figures,
            sources: ranked(&vision.image_sources, source_named, "cns_ai_sources_none"),
            domains: vision.top_domains.into_iter().map(DomainRow::of).collect(),
            gallery: Gallery::of(None, picked.narrowed),
            text: texts(TEXTS),
        }
    }
}

fn servers(aegis: &Aegis) -> Bars {
    let servers = aegis.guilds.iter().map(|server| {
        let name = server.name.as_ref().unwrap_or(&server.guild_id);
        let toxic = share(server.toxic, server.analyzed, 1);
        Ranked::new(name.clone(), server.analyzed)
            .sub(text_with("cns_ai_server_toxic", &[("share", &toxic)]))
            .leading_to(format!("/admin/servers/{}", server.guild_id))
    });
    Bars::written(servers.collect(), "cns_ai_servers_none", 10, compact)
}

fn emotions(counts: &HashMap<String, f64>, whole: f64) -> Vec<Emotion> {
    EMOTIONS
        .into_iter()
        .map(|(name, label)| {
            let count = counts.get(name).copied().unwrap_or_default();
            Emotion {
                label: text(label),
                width: count / whole * 100.0,
                share: share(count, whole, 0),
            }
        })
        .collect()
}

/// The curves in each of their drawings; none without two days to draw.
fn drawn(series: &[Day], picked: &str) -> Vec<Drawn> {
    if series.len() < 2 {
        return Vec::new();
    }
    let layers = || {
        vec![
            Layer {
                label: text("cns_ai_series_analysed"),
                color: BLUE,
                values: series.iter().map(|day| day.analyzed).collect(),
            },
            Layer {
                label: text("cns_ai_series_toxic"),
                color: YELLOW,
                values: series.iter().map(|day| day.toxic).collect(),
            },
        ]
    };
    let names: Vec<String> = series.iter().map(|day| short_day(&day.date_key)).collect();
    Drawn::each(&names, layers, &whole, picked)
}

/// A figure of what was read, a dash without it.
fn figure<T>(
    label: &str,
    read: Option<&T>,
    value: impl FnOnce(&T) -> String,
    hint: impl FnOnce(&T) -> String,
) -> StillFigure {
    let value = read.map_or_else(|| NOTHING.to_string(), value);
    StillFigure::of(label, value).hint(read.map(hint))
}

fn aegis_figures(aegis: Option<&Aegis>) -> Vec<StillFigure> {
    let series = aegis.map_or(&[] as &[Day], |aegis| aegis.series.as_slice());
    let analyzed: Vec<f64> = series.iter().map(|day| day.analyzed).collect();
    let toxic: Vec<f64> = series.iter().map(|day| day.toxic).collect();
    vec![
        figure(
            "cns_ai_analysed",
            aegis,
            |aegis| compact(aegis.analyzed),
            |aegis| {
                counted(
                    aegis.enabled_guilds,
                    "cns_ai_on_servers_one",
                    "cns_ai_on_servers_many",
                )
            },
        )
        .recent(&analyzed),
        figure(
            "cns_ai_toxicity",
            aegis,
            |aegis| share(aegis.toxic, aegis.analyzed, 2),
            |aegis| {
                let severe = number(aegis.severe);
                let toxic = whole(aegis.toxic);
                let named = [("toxic", toxic.as_str()), ("severe", severe.as_str())];
                text_with("cns_ai_toxicity_about", &named)
            },
        )
        .recent(&toxic),
        figure(
            "cns_ai_reviews",
            aegis,
            |aegis| number(aegis.pending_reviews),
            |_| text("cns_ai_reviews_about"),
        ),
        figure("cns_ai_confirmed", aegis, Aegis::precision, |aegis| {
            text_with("cns_ai_confirmed_about", &[("n", &number(aegis.late))])
        }),
    ]
}

impl Aegis {
    /// How many of the detections reviewed were right.
    fn precision(&self) -> String {
        let count = |status: &str| self.status.get(status).copied().unwrap_or_default();
        let confirmed = count("CONFIRMED");
        share(confirmed, confirmed + count("DISMISSED"), 0)
    }
}

fn vision_figures(vision: Option<&Vision>) -> Vec<StillFigure> {
    vec![
        figure(
            "cns_ai_images",
            vision,
            |vision| compact(vision.images),
            |vision| {
                let shared = compact(vision.global_images);
                let new = number(vision.new_images);
                let named = [("shared", shared.as_str()), ("new", new.as_str())];
                text_with("cns_ai_images_about", &named)
            },
        ),
        figure(
            "cns_ai_domains",
            vision,
            |vision| compact(vision.domains),
            |vision| {
                let everywhere = compact(vision.global_domains);
                text_with("cns_ai_domains_about", &[("n", &everywhere)])
            },
        ),
        figure(
            "cns_ai_samples",
            vision,
            |vision| compact(vision.text_samples),
            |_| text("cns_ai_samples_about"),
        ),
        figure(
            "cns_ai_reviews",
            vision,
            |vision| number(vision.reviews.get("PENDING").copied().unwrap_or_default()),
            |vision| {
                format!(
                    "{} {}",
                    counted(
                        vision.enabled_lists,
                        "cns_ai_lists_one",
                        "cns_ai_lists_many"
                    ),
                    counted(
                        vision.guilds_with_lists,
                        "cns_ai_on_servers_one",
                        "cns_ai_on_servers_many",
                    ),
                )
            },
        ),
    ]
}

impl Queue {
    /// Its tone, its name and what it means.
    fn state(&self, enabled: i64) -> (&'static str, &'static str, String) {
        if self.backend == "stopped" {
            let tone = if enabled > 0 { "danger" } else { "neutral" };
            let about = text("cns_ai_queue_stopped_about");
            (tone, "cns_ai_queue_stopped", about)
        } else if self.dropped > 0 {
            let about = counted(
                self.dropped,
                "cns_ai_queue_dropped_one",
                "cns_ai_queue_dropped_many",
            );
            ("danger", "cns_ai_queue_dropped", about)
        } else if self.depth > self.concurrency * LATE_FROM {
            let about = text_with("cns_ai_queue_late_about", &[("n", &number(self.depth))]);
            ("warning", "cns_ai_queue_late", about)
        } else if self.failed > self.processed * FAILING_FROM && self.failed > FEW_FAILURES {
            let failing = share(self.failed, self.processed + self.failed, 1);
            let about = text_with("cns_ai_queue_failing_about", &[("share", &failing)]);
            ("warning", "cns_ai_queue_failing", about)
        } else {
            let about = text("cns_ai_queue_fine_about");
            ("success", "cns_ai_queue_fine", about)
        }
    }

    fn facts(&self) -> Vec<Fact> {
        let running = format!("{}/{}", self.active, self.concurrency);
        [
            ("cns_ai_depth", number(self.depth)),
            ("cns_ai_running", running),
            ("cns_ai_processed", compact(self.processed)),
            ("cns_ai_failed", whole(self.failed)),
            ("cns_ai_dropped", number(self.dropped)),
        ]
        .into_iter()
        .map(|(label, value)| Fact::named(text(label), LocalDate::said(value)))
        .collect()
    }
}

impl QueueState {
    fn of(aegis: Option<&Aegis>) -> Self {
        let Some(aegis) = aegis else {
            return Self {
                label: text("cns_ai_queue_checking"),
                tone: "neutral",
                is_alarming: false,
                about: String::new(),
                backend: String::new(),
                facts: Vec::new(),
            };
        };
        let queue = &aegis.queue;
        let (tone, label, about) = queue.state(aegis.enabled_guilds);
        Self {
            label: text(label),
            tone,
            is_alarming: matches!(tone, "warning" | "danger"),
            about,
            backend: text(match queue.backend.as_str() {
                "redis" => "cns_ai_backend_redis",
                "memory" => "cns_ai_backend_memory",
                _ => "cns_ai_backend_stopped",
            }),
            facts: queue.facts(),
        }
    }
}

impl DomainRow {
    fn of(domain: Domain) -> Self {
        let source = source_named(&domain.source);
        let when = ago(Some(&domain.last_seen_at));
        Self {
            about: text_with(
                "cns_ai_domain_seen",
                &[("source", &source), ("when", &when)],
            ),
            is_global: domain.global,
            hits: compact(domain.hits),
            domain: domain.domain,
        }
    }
}
