//! `/admin/analytics/segments`: the servers grouped by size, source or kind, how
//! many of each group pay, and those too large for their plan. `?open=` shows the
//! servers of a group beside the page.
use runique::prelude::*;

use super::{
    Asked, Picked, or_note,
    server_drawer::ServerDrawer,
    wording::{euros, exact_percent},
};
use crate::{
    administration::analytics::segments,
    pages::{
        administration::visit::Visit,
        dashboard::shared::{
            measures::PageTab,
            route_answers::read_long_answer_or_say,
            translated_texts::{number, text},
        },
    },
};

const TEMPLATE: &str = "pages/administration/analytics/segments.html";
/// What the servers are grouped by.
pub(super) const DIMENSIONS: [(&str, &str); 5] = [
    ("size", "cns_an_seg_size"),
    ("source", "cns_an_seg_source"),
    ("instance", "cns_an_seg_instance"),
    ("locale", "cns_an_seg_locale"),
    ("kind", "cns_an_seg_kind"),
];

const TEXTS: &[&str] = &[
    "cns_an_seg_by",
    "cns_an_seg_col",
    "cns_an_seg_col_better",
    "cns_an_seg_col_conversion",
    "cns_an_seg_col_current",
    "cns_an_seg_col_paying",
    "cns_an_seg_col_recurring",
    "cns_an_seg_col_trials",
    "cns_an_seg_col_worth",
    "cns_an_seg_large",
    "cns_an_seg_large_about",
    "cns_an_seg_large_none",
    "cns_an_seg_large_none_about",
    "cns_an_seg_none",
    "cns_an_seg_none_about",
    "cns_an_srv_next",
    "cns_an_srv_none",
    "cns_an_srv_previous",
    "cns_col_members",
    "cns_col_server",
    "cns_space_servers",
    "common_close",
];

/// What `/api/admin/analytics/segments` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Segments {
    distribution: Vec<Segment>,
    out_of_tier_matrix: Vec<Large>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Segment {
    bucket: String,
    total_guilds: i64,
    paying_guilds: i64,
    trial_guilds: i64,
    conversion_rate: f64,
    mrr_cents: i64,
    avg_ltv_cents: i64,
}

/// A server larger than its plan.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Large {
    guild_id: String,
    guild_name: String,
    member_count: i64,
    current_plan: String,
    recommended_plan: String,
    mrr_cents: i64,
}

/// What `pages/administration/analytics/segments.html` shows.
#[derive(Serialize)]
struct SegmentsShown {
    dimensions: Vec<PageTab>,
    /// `None` when they couldn't be read.
    tables: Option<Tables>,
    drawer: Option<ServerDrawer>,
}

#[derive(Serialize)]
struct Tables {
    segments: Vec<SegmentRow>,
    large: Vec<LargeRow>,
}

#[derive(Serialize)]
struct SegmentRow {
    name: String,
    /// Opens its servers beside the page.
    opens: String,
    servers: String,
    paying: String,
    trials: String,
    conversion: String,
    recurring: String,
    worth: String,
}

#[derive(Serialize)]
struct LargeRow {
    id: String,
    name: String,
    members: String,
    current: String,
    better: String,
    recurring: String,
}

pub(super) async fn show(visit: Visit, picked: &Picked, asked: &Asked) -> Response {
    let mut asks = picked.asks();
    asks.insert("dimension".to_string(), picked.by.to_string());
    let opened = asked.open.as_deref().filter(|bucket| !bucket.is_empty());
    let (segments, drawer) = tokio::join!(
        read_long_answer_or_say::<Segments>(segments::read(
            visit.engine(),
            visit.admin(),
            Query(asks)
        )),
        async {
            match opened {
                Some(bucket) => {
                    let page = asked.page.as_deref();
                    Some(ServerDrawer::read(&visit, picked, bucket, page).await)
                }
                None => None,
            }
        },
    );
    let mut failure = None;
    let segments = or_note(segments, &mut failure);
    let shown = SegmentsShown {
        dimensions: DIMENSIONS
            .iter()
            .map(|(by, label)| PageTab {
                label: text(label),
                icon: "",
                href: Picked {
                    by,
                    ..picked.clone()
                }
                .link(),
                active: *by == picked.by,
            })
            .collect(),
        tables: segments.map(|segments| Tables::of(segments, picked)),
        drawer,
    };
    picked.send(visit, TEMPLATE, TEXTS, failure, shown).await
}

/// The name of a group; the servers without a value have one of the bot's.
pub(super) fn name_of(bucket: &str) -> Option<String> {
    match bucket {
        "" => None,
        "inconnu" => Some(text("cns_an_seg_unknown")),
        "principale" => Some(text("cns_an_seg_main")),
        bucket => Some(bucket.to_string()),
    }
}

impl Tables {
    fn of(answer: Segments, picked: &Picked) -> Self {
        Self {
            segments: answer
                .distribution
                .iter()
                .map(|segment| SegmentRow {
                    name: name_of(&segment.bucket).unwrap_or_else(|| text("cns_an_seg_blank")),
                    opens: ServerDrawer::link(picked, &segment.bucket, 1),
                    servers: number(segment.total_guilds),
                    paying: number(segment.paying_guilds),
                    trials: number(segment.trial_guilds),
                    conversion: exact_percent(segment.conversion_rate),
                    recurring: euros(segment.mrr_cents),
                    worth: euros(segment.avg_ltv_cents),
                })
                .collect(),
            large: answer
                .out_of_tier_matrix
                .into_iter()
                .map(|server| LargeRow {
                    id: server.guild_id,
                    name: server.guild_name,
                    members: number(server.member_count),
                    current: server.current_plan,
                    better: server.recommended_plan,
                    recurring: euros(server.mrr_cents),
                })
                .collect(),
        }
    }
}
