//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    PERIODS, Picked, TEXTS,
    module_figures::{aegis_figures, vision_figures},
    queue::QueueState,
};
use crate::{
    layout::figures::{Bars, Ranked, StillFigure, ago, compact, share},
    servers::server_sheet::overview::{BLUE, Drawn, YELLOW, drawings, whole_number_text},
    supervision::ai_supervision::{
        answers::{Aegis, Day, Domain, Supervision, Training},
        gallery::{Gallery, source_named},
        training::TrainingCard,
    },
};
use pages_core::dashboard::shared::{
    figures::{charts::Layer, measures::PageTab},
    writing::translated_texts::{Texts, short_day, text, text_with, texts},
};

const EMOTIONS: [(&str, &str); 6] = [
    ("joy", "aegis_emotion_joy"),
    ("neutral", "aegis_emotion_neutral"),
    ("surprise", "aegis_emotion_surprise"),
    ("sad", "aegis_emotion_sad"),
    ("anger", "aegis_emotion_anger"),
    ("fear", "aegis_emotion_fear"),
];

/// What `pages/administration/ai_supervision.html` shows.
#[derive(Serialize)]
pub(super) struct AiSupervision {
    pub(super) failure: Option<String>,
    pub(super) periods: Vec<PageTab>,
    pub(super) days: &'static str,
    pub(super) drawing: &'static str,
    pub(super) queue: QueueState,
    pub(super) aegis_figures: Vec<StillFigure>,
    pub(super) drawings: Vec<PageTab>,
    pub(super) charts: Vec<Drawn>,
    pub(super) emotions_about: String,
    pub(super) emotions: Vec<Emotion>,
    pub(super) kinds: Bars,
    pub(super) actions: Bars,
    pub(super) servers: Bars,
    pub(super) training: TrainingCard,
    pub(super) vision_figures: Vec<StillFigure>,
    pub(super) sources: Bars,
    pub(super) domains: Vec<DomainRow>,
    pub(super) gallery: Gallery,
    pub(super) text: Texts,
}

#[derive(Serialize)]
pub(super) struct Emotion {
    label: String,
    width: f64,
    share: String,
}

#[derive(Serialize)]
pub(super) struct DomainRow {
    domain: String,
    about: String,
    is_global: bool,
    pub(super) hits: String,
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
    pub(super) fn of(read: Option<Supervision>, failure: Option<String>, picked: Picked) -> Self {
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

pub(super) fn servers(aegis: &Aegis) -> Bars {
    let servers = aegis.guilds.iter().map(|server| {
        let name = server.name.as_ref().unwrap_or(&server.guild_id);
        let toxic = share(server.toxic, server.analyzed, 1);
        Ranked::new(name.clone(), server.analyzed)
            .sub(text_with("cns_ai_server_toxic", &[("share", &toxic)]))
            .leading_to(format!("/admin/servers/{}", server.guild_id))
    });
    Bars::written(servers.collect(), "cns_ai_servers_none", 10, compact)
}

pub(super) fn emotions(counts: &HashMap<String, f64>, whole: f64) -> Vec<Emotion> {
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
    Drawn::each(&names, layers, &whole_number_text, picked)
}

impl DomainRow {
    pub(super) fn of(domain: Domain) -> Self {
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
