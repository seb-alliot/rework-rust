//! The figures of AegisAI and of Kotbo Vision.
use crate::{
    layout::figures::{NOTHING, StillFigure, compact, share},
    servers::server_sheet::overview::whole_number_text,
    supervision::ai_supervision::answers::{Aegis, Day, Vision},
};
use pages_core::dashboard::shared::writing::translated_texts::{counted, number, text, text_with};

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

pub(super) fn aegis_figures(aegis: Option<&Aegis>) -> Vec<StillFigure> {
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
                let toxic = whole_number_text(aegis.toxic);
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

pub(super) fn vision_figures(vision: Option<&Vision>) -> Vec<StillFigure> {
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
