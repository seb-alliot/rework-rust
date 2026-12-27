//! `/admin/analytics`: where the servers come from, what they pay, who stays and
//! what they open, as `admin/Analytics.svelte`. Each view has its address and its
//! file; what they share is here: the period, the comparison, the export.
mod alerts;
pub mod dashboard_use;
pub mod income;
mod names;
mod routes;
mod server_groups;
mod views;
mod wording;

use runique::prelude::*;

use administration_frame::visit::Visit;
use dashboard_use::{module_fleet, usage};
use income::{acquisition, revenue};
use server_groups::{retention, segments};
use tools::writing::translated_texts::Texts;
use views::{Head, Picked, View};

pub use routes::routes;

/// The periods, and what each is called.
const PERIODS: [(&str, &str); 4] = [
    ("7d", "an_period_7d"),
    ("30d", "an_period_30d"),
    ("90d", "an_period_90d"),
    ("12m", "cns_an_period_year"),
];

const USUAL_PERIOD: &str = "30d";

const ON: &str = "1";

/// Said by the buttons over a view.
const HEAD_TEXTS: &[&str] = &[
    "an_export_csv",
    "anx_tab_compare",
    "cns_an_csv_exported",
    "cns_an_csv_failed",
    "cns_period",
    "cns_refresh",
    "cns_retry",
];

#[derive(Deserialize)]
pub struct ViewInPath {
    view: String,
}

/// What of it is shown.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// The view, in the links kept from before each had its address.
    tab: Option<String>,
    period: Option<String>,
    compare: Option<String>,
    curve: Option<String>,
    drawing: Option<String>,
    /// What the servers are grouped by, the group opened beside, and its page.
    by: Option<String>,
    open: Option<String>,
    page: Option<String>,
    /// The only server the usage is read of.
    guild: Option<String>,
    /// Shows the buttons nobody clicked.
    idle: Option<String>,
}

/// What a template of `pages/administration/analytics/` shows.
#[derive(Serialize)]
struct Page<T> {
    head: Head,
    /// Why some of it couldn't be read.
    failure: Option<String>,
    shown: T,
    text: &'static Texts,
}

pub async fn analytics(Query(asked): Query<Asked>, visit: Visit) -> Response {
    let former = asked.tab.as_deref().and_then(View::named);
    if let Some(view) = former.filter(|view| *view != View::Acquisition) {
        return Redirect::to(view.path()).into_response();
    }
    show(View::Acquisition, &asked, visit).await
}

/// An unknown view shows the first one.
pub async fn analytics_view(
    Path(ViewInPath { view }): Path<ViewInPath>,
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Response {
    let view = View::named(&view).unwrap_or(View::Acquisition);
    show(view, &asked, visit).await
}

async fn show(view: View, asked: &Asked, visit: Visit) -> Response {
    let picked = Picked::of(view, asked);
    match view {
        View::Acquisition => acquisition::show(visit, &picked).await,
        View::Revenue => revenue::show(visit, &picked).await,
        View::Segments => segments::show(visit, &picked, asked).await,
        View::Retention => retention::show(visit, &picked).await,
        View::Alerts => alerts::show(visit, &picked).await,
        View::Usage => usage::show(visit, &picked, asked).await,
        View::Modules => module_fleet::show(visit, &picked).await,
    }
}

/// What was read; the first reason something wasn't is kept in `failure`.
fn or_note<T>(answer: Result<T, String>, failure: &mut Option<String>) -> Option<T> {
    match answer {
        Ok(answer) => Some(answer),
        Err(why) => {
            failure.get_or_insert(why);
            None
        }
    }
}
