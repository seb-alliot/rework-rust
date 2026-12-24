//! `/admin/ai`: the two modules that analyse what is posted, AegisAI and Kotbo
//! Vision, as `admin/AiSupervision.svelte`: whether they keep up, what they
//! detect and what awaits a decision.
mod answers;
mod gallery;
mod module_figures;
mod page_content;
mod queue;
mod training;

use runique::prelude::*;

use self::{
    answers::{Aegis, Images, Queue, Supervision, Training},
    gallery::{Gallery, Narrowed},
    training::TrainingCard,
};
use crate::{
    layout::{
        console::Console,
        figures::{Fact, compact, share},
        visit::Visit,
    },
    servers::server_sheet::{
        known,
        overview::{DRAWINGS, whole_number_text},
    },
};
use page_content::AiSupervision;
use pages_core::dashboard::shared::{
    page::page_links::query_of,
    writing::{
        local_dates::LocalDate,
        translated_texts::{counted, number, text, text_with},
    },
};
use queue::{FAILING_FROM, FEW_FAILURES, LATE_FROM};

const TEMPLATE: &str = "pages/administration/ai_supervision.html";

const PATH: &str = "/admin/ai";

const PERIODS: [(&str, &str); 3] = [
    ("7", "an_period_7d"),
    ("30", "an_period_30d"),
    ("90", "an_period_90d"),
];

const USUAL_PERIOD: &str = "30";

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

impl Aegis {
    /// How many of the detections reviewed were right.
    fn precision(&self) -> String {
        let count = |status: &str| self.status.get(status).copied().unwrap_or_default();
        let confirmed = count("CONFIRMED");
        share(confirmed, confirmed + count("DISMISSED"), 0)
    }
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
            ("cns_ai_failed", whole_number_text(self.failed)),
            ("cns_ai_dropped", number(self.dropped)),
        ]
        .into_iter()
        .map(|(label, value)| Fact::named(text(label), LocalDate::said(value)))
        .collect()
    }
}
