//! What the events of the dashboard say more than their count: where a page was
//! opened from, on which device, how fast it was.
use runique::prelude::{Deserialize, Serialize};

use crate::{
    analytics::wording::{Line, drawn},
    layout::figures::NOTHING,
};
use pages_core::dashboard::shared::writing::translated_texts::{number, percent, text, text_with};

/// What a detail is called, by its event.
const NAMES: [(&str, &str, &str); 31] = [
    ("page_view", "entry", "cns_an_met_entry"),
    ("page_view", "sidebar", "cns_an_met_sidebar"),
    ("page_view", "favorite", "cns_an_met_favorite"),
    ("page_view", "palette", "cns_an_met_palette"),
    ("page_view", "history", "cns_an_met_history"),
    ("page_view", "reload", "cns_an_met_reload"),
    ("page_view", "redirect", "cns_an_met_redirect"),
    ("page_view", "link", "cns_an_met_link"),
    ("session_start", "desktop", "cns_an_met_desktop"),
    ("session_start", "tablet", "cns_an_met_tablet"),
    ("session_start", "mobile", "cns_an_met_mobile"),
    ("palette", "open", "cns_an_met_opened"),
    ("palette", "search_hit", "cns_an_met_hit"),
    ("palette", "search_empty", "cns_an_met_empty"),
    ("palette", "ask_hit", "cns_an_met_ask_hit"),
    ("palette", "ask_empty", "cns_an_met_ask_empty"),
    ("unsaved_prompt", "save", "cns_an_met_saved"),
    ("unsaved_prompt", "discard", "cns_an_met_discarded"),
    ("unsaved_prompt", "save_failed", "cns_an_met_save_failed"),
    ("session_env", "theme:dark", "cns_an_met_dark"),
    ("session_env", "theme:light", "cns_an_met_light"),
    ("session_env", "locale:fr", "cns_an_met_french"),
    ("session_env", "locale:en", "cns_an_met_english"),
    ("session_env", "display:pwa", "cns_an_met_installed"),
    ("session_env", "display:browser", "cns_an_met_browser"),
    ("session_env", "reduced_motion", "cns_an_met_still"),
    ("session_env", "vw_lt640", "cns_an_met_under_640"),
    ("session_env", "vw_640_1024", "cns_an_met_from_640"),
    ("session_env", "vw_1024_1440", "cns_an_met_from_1024"),
    ("session_env", "vw_1440_1920", "cns_an_met_from_1440"),
    ("session_env", "vw_gte1920", "cns_an_met_from_1920"),
];
/// What was picked in the palette, after its kind.
const CHOICE: &str = "select:";
/// How long the first load of a session takes, up to three moments.
const SPEEDS: [(&str, &str); 3] = [
    ("ttfb", "cns_an_use_ttfb"),
    ("fcp", "cns_an_use_fcp"),
    ("lcp", "cns_an_use_lcp"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    event: String,
    dimension: String,
    count: i64,
    value_sum: i64,
}

#[derive(Serialize)]
pub struct Details {
    entries: Vec<Line>,
    devices: Vec<Line>,
    palette: Vec<Line>,
    /// The themes and the languages, then the widths.
    display: Vec<Line>,
    widths: Vec<Line>,
    unsaved: Vec<Line>,
    api_errors: Vec<Line>,
    js_errors: Vec<Line>,
    speeds: Vec<Speed>,
}

#[derive(Serialize)]
struct Speed {
    label: String,
    value: String,
}

impl Detail {
    fn name(&self) -> String {
        if self.event == "palette"
            && let Some(name) = self.dimension.strip_prefix(CHOICE)
        {
            return text_with("cns_an_met_choice", &[("name", name)]);
        }
        NAMES
            .iter()
            .find(|(event, dimension, _)| *event == self.event && *dimension == self.dimension)
            .map_or_else(|| self.dimension.clone(), |(.., name)| text(name))
    }
}

/// The details of `event` that `keeps` picks, and the share of each.
fn lines(details: &[Detail], event: &str, keeps: impl Fn(&str) -> bool) -> Vec<Line> {
    let kept: Vec<&Detail> = details
        .iter()
        .filter(|detail| detail.event == event && keeps(&detail.dimension))
        .collect();
    let total: i64 = kept.iter().map(|detail| detail.count).sum();
    let lines = kept.into_iter().map(|detail| {
        let share = detail.count as f64 / total.max(1) as f64 * 100.0;
        let said = format!("{} · {}", number(detail.count), percent(share, 1));
        Line::new(detail.name(), detail.count as f64, said)
    });
    drawn(lines.collect())
}

impl Details {
    pub fn of(details: &[Detail]) -> Self {
        let all = |event: &str| lines(details, event, |_| true);
        let environment = |keeps: fn(&str) -> bool| lines(details, "session_env", keeps);
        Self {
            entries: all("page_view"),
            devices: all("session_start"),
            palette: all("palette"),
            display: environment(|name| name.starts_with("theme:") || name.starts_with("locale:")),
            widths: environment(|name| name.starts_with("vw_")),
            unsaved: all("unsaved_prompt"),
            api_errors: all("api_error"),
            js_errors: all("js_error"),
            speeds: SPEEDS
                .iter()
                .map(|(name, label)| {
                    let measured = details.iter().find(|detail| {
                        detail.event == "web_vital" && detail.dimension == *name && detail.count > 0
                    });
                    let average = measured.map(|measured| {
                        let ms = measured.value_sum as f64 / measured.count as f64;
                        text_with("cns_ms", &[("n", &number(ms.round() as i64))])
                    });
                    Speed {
                        label: text(label),
                        value: average.unwrap_or_else(|| NOTHING.to_string()),
                    }
                })
                .collect(),
        }
    }
}
