//! The detections, to review first (`AegisReviewQueue.svelte`). Each says who,
//! where, which score, which emotion and what the bot did; the staff confirms
//! it, calls it a false positive (what the bot did alone is undone) or lifts
//! a slow mode.
mod detection;

use chrono_tz::Tz;
use runique::prelude::*;

use detection::{Detection, Shown, shown_detection};
use page_settings_cards::{self as settings_cards, Config};
use pages_core::dashboard::shared::{
    page::filter_links::FilterLink, page::member_visit::Visit, people::shown_members::MemberFiles,
    writing::translated_texts::text,
};

const STATUSES: [(&str, &str); 5] = [
    ("PENDING", "aegis_filter_pending"),
    ("AUTO", "aegis_filter_auto"),
    ("CONFIRMED", "aegis_filter_confirmed"),
    ("DISMISSED", "aegis_filter_dismissed"),
    ("ALL", "aegis_filter_all"),
];

/// `/aegis/detections`: 30 by page.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(default)]
    detections: Vec<Detection>,
    #[serde(default)]
    has_more: bool,
}

#[derive(Serialize)]
pub struct Review {
    /// As `components/actions/filters.html` takes them.
    filters: Vec<FilterLink>,
    status: &'static str,
    /// The pages of detections shown.
    pages: u32,
    /// `None` when the bot doesn't answer.
    detections: Option<Vec<Shown>>,
    /// The address of one more page, when there is.
    more: Option<String>,
    may_review: bool,
}

impl Review {
    #[allow(clippy::too_many_arguments)]
    pub async fn load(
        visit: &Visit,
        members: &MemberFiles<'_>,
        zone: &Tz,
        status: Option<&str>,
        pages: u32,
        config: &Config,
        may_review: bool,
    ) -> Self {
        let status = STATUSES
            .iter()
            .map(|(value, _)| *value)
            .find(|value| Some(*value) == status)
            .unwrap_or("PENDING");
        let mut found: Option<Vec<Detection>> = None;
        let mut has_more = false;
        for _ in 0..pages {
            let mut asked = Vec::new();
            if status != "ALL" {
                asked.push(format!("status={status}"));
            }
            if let Some(last) = found.as_ref().and_then(|found| found.last()) {
                asked.push(format!("before={}", urlencoding::encode(&last.created_at)));
            }
            let path = if asked.is_empty() {
                "/aegis/detections".to_string()
            } else {
                format!("/aegis/detections?{}", asked.join("&"))
            };
            let Some(page) = visit.ask_bot::<Page>(&path).await else {
                has_more = false;
                break;
            };
            found.get_or_insert_with(Vec::new).extend(page.detections);
            has_more = page.has_more;
            if !has_more {
                break;
            }
        }
        let here = |status: &str, pages: u32| {
            let pages = if pages > 1 {
                format!("&pages={pages}")
            } else {
                String::new()
            };
            format!("?sub=review&status={status}{pages}")
        };
        let review = settings_cards::whole_number_in(config, "reviewThreshold").unwrap_or(80);
        let auto = settings_cards::whole_number_in(config, "autoThreshold").unwrap_or(95);
        let more = (has_more && pages < 10).then(|| here(status, pages + 1));
        Self {
            filters: STATUSES
                .iter()
                .map(|(value, label)| FilterLink {
                    label: text(label),
                    href: here(value, 1),
                    active: *value == status,
                })
                .collect(),
            status,
            pages,
            detections: found.map(|found| {
                found
                    .into_iter()
                    .map(|detection| {
                        shown_detection(detection, members, zone, review, auto, may_review)
                    })
                    .collect()
            }),
            more,
            may_review,
        }
    }
}
