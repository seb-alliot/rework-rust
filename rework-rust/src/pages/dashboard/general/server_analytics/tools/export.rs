//! The export of Analytics: what to take (the open category, all of them, a
//! ready-made lot, a pick, or what was shown), in which format, and where
//! `export.js` reads the data of each category, whether it was opened or not.
use std::collections::BTreeMap;

use runique::prelude::{serde_json, *};

use server_analytics_frame::{
    overview::Ask,
    sections::{SECTIONS, Section},
};
use tools::writing::translated_texts::{text, text_with};

/// The categories that have data to give. The climate, the website and the
/// automations only have what is shown.
const WITH_DATA: [&str; 7] = [
    "activity",
    "members",
    "growth",
    "channels",
    "content",
    "moderation",
    "staff",
];

/// What `analytics_export` of `components/analytics/export.html` shows.
#[derive(Serialize)]
pub struct Export {
    lots: Vec<Lot>,
    /// The categories to pick from, for the lot « custom ».
    categories: Vec<Category>,
    tabs: Vec<Tab>,
    formats: Vec<Format>,
    /// As JSON: the open category, the addresses of each category
    /// (`{"activity": [["activite", "/api/…"]]}`), and those of the open view.
    category: &'static str,
    sources: String,
    shown: String,
}

#[derive(Serialize)]
struct Lot {
    id: &'static str,
    label: String,
    description: String,
    is_picked: bool,
    /// As JSON: the categories it takes.
    takes: String,
}

#[derive(Serialize)]
struct Category {
    id: &'static str,
    label: String,
}

#[derive(Serialize)]
struct Tab {
    label: String,
    href: Option<String>,
}

#[derive(Serialize)]
struct Format {
    value: &'static str,
    label: String,
}

/// The addresses a category is read at, under the name of their sheets.
fn sources_of(ask: &Ask<'_>, category: &str) -> Vec<(&'static str, String)> {
    let settings = ask.settings;
    let (all, period) = (settings.query(), settings.period_query());
    let at = |path: &str, query: &str| format!("{}{path}?{query}", ask.api);
    match category {
        "activity" => vec![
            ("activite", at("/analytics/activity", &all)),
            (
                "top_membres",
                at(
                    "/analytics/activity/rankings",
                    &format!("{all}&metric=messages&dimension=members&limit=500"),
                ),
            ),
            (
                "top_salons",
                at(
                    "/analytics/activity/rankings",
                    &format!("{all}&metric=messages&dimension=channels&limit=500"),
                ),
            ),
            ("commandes", at("/analytics/commands/stats", &period)),
        ],
        "members" => vec![
            (
                "membres",
                at(
                    "/analytics/members/overview",
                    &if settings.include_bots {
                        format!("{period}&includeBots=1")
                    } else {
                        period
                    },
                ),
            ),
            ("engagement", at("/analytics/audience/engagement", &all)),
            ("cycle_de_vie", at("/analytics/audience/lifecycle", &all)),
        ],
        "growth" => vec![
            (
                "croissance",
                at(
                    "/analytics/growth-retention",
                    &if settings.is_custom() {
                        period
                    } else {
                        format!("days={}", settings.days())
                    },
                ),
            ),
            ("parcours", at("/analytics/audience/funnel", &all)),
            ("cohortes", at("/analytics/audience/cohorts", &all)),
        ],
        "channels" => vec![
            ("salons", at("/analytics/channel-tree", &period)),
            ("reponses", at("/analytics/conversation/responses", &all)),
        ],
        "content" => vec![("contenu", at("/analytics/content", &all))],
        "moderation" => vec![("moderation", at("/analytics/insights/moderation", &period))],
        "staff" => vec![(
            "staff",
            at(
                "/analytics/insights/staff",
                &format!(
                    "{period}&tz={}",
                    runique::urlencoding::encode(ask.zone.name())
                ),
            ),
        )],
        _ => Vec::new(),
    }
}

/// What the open view was drawn from: « what was shown » gathers those of the
/// views opened during the visit.
fn parts_of_open_view(ask: &Ask<'_>, section: &Section, view: &str) -> Vec<(&'static str, String)> {
    let settings = ask.settings;
    let (all, period) = (settings.query(), settings.period_query());
    let at = |path: &str, query: &str| format!("{}{path}?{query}", ask.api);
    let zone = runique::urlencoding::encode(ask.zone.name()).into_owned();
    match view {
        "overview" | "messages" | "voice" => {
            let mut legacy = format!("{period}&tz={zone}");
            if !settings.is_custom() && settings.days() == 1 {
                legacy.push_str("&granularity=30");
            }
            vec![("legacy", at("/analytics", &legacy))]
        }
        "heatmap" => vec![(
            "heatmap",
            at(
                "/analytics/heatmap",
                &format!("{period}&compare=1&tz={zone}"),
            ),
        )],
        "commands" => vec![("commands", at("/analytics/commands/stats", &period))],
        "members" => vec![("members", at("/analytics/members/overview", &period))],
        "engagement" => vec![("engagement", at("/analytics/audience/engagement", &all))],
        "lifecycle" => vec![("lifecycle", at("/analytics/audience/lifecycle", &all))],
        "reaction-roles" => vec![(
            "reaction-roles",
            at("/analytics/reaction-roles/stats", &period),
        )],
        "social" => vec![("network", at("/analytics/conversation/network", &all))],
        "growth" => vec![("growthInsights", at("/analytics/insights/growth", &period))],
        "funnel" => vec![("funnel", at("/analytics/audience/funnel", &all))],
        "channels" => vec![("channels", at("/analytics/channel-tree", &period))],
        "responses" => vec![(
            "responseTimes",
            at("/analytics/conversation/responses", &all),
        )],
        "channel-health" => vec![(
            "channelHealth",
            at("/analytics/conversation/channel-health", &period),
        )],
        "words" => vec![("risingWords", at("/analytics/insights/words", &period))],
        "moderation" => vec![(
            "moderationTrends",
            at("/analytics/insights/moderation", &period),
        )],
        "staff" | "performance" | "tickets" => vec![(
            "staffInsights",
            at("/analytics/insights/staff", &format!("{period}&tz={zone}")),
        )],
        "climate" => vec![("climate", at("/analytics/climate", &period))],
        _ if section.id == "content" => vec![("content", at("/analytics/content", &all))],
        _ => Vec::new(),
    }
}

/// As the script reads it.
fn written(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// The dialog of the export, opened from the category `section`, on `view`.
pub fn load(ask: &Ask<'_>, section: &Section, view: &str) -> Export {
    let exportable: Vec<&Section> = SECTIONS
        .iter()
        .filter(|section| WITH_DATA.contains(&section.id))
        .collect();
    let every: Vec<&str> = exportable.iter().map(|section| section.id).collect();
    let has_data = WITH_DATA.contains(&section.id);
    let lot = |id, label: String, description: String, takes: &[&str]| Lot {
        id,
        label,
        description,
        is_picked: false,
        takes: written(&takes),
    };
    let mut lots = Vec::new();
    if has_data {
        lots.push(lot(
            "page",
            text_with("anx_exp_lot_page", &[("name", &text(section.label))]),
            text("anx_exp_lot_page_desc"),
            &[section.id],
        ));
    }
    lots.push(lot(
        "all",
        text("anx_exp_lot_all"),
        text_with(
            "anx_exp_lot_all_desc",
            &[("count", &exportable.len().to_string())],
        ),
        &every,
    ));
    lots.push(lot(
        "members",
        text("anx_exp_lot_members"),
        text("anx_exp_lot_members_desc"),
        &["members", "growth"],
    ));
    lots.push(lot(
        "moderation",
        text("anx_exp_lot_moderation"),
        text("anx_exp_lot_moderation_desc"),
        &["moderation", "staff"],
    ));
    lots.push(lot(
        "custom",
        text("anx_exp_lot_custom"),
        text("anx_exp_lot_custom_desc"),
        &[],
    ));
    lots.push(lot(
        "screen",
        text("anx_exp_lot_screen"),
        text("anx_exp_lot_screen_desc"),
        &[],
    ));
    lots[0].is_picked = true;
    let sources: BTreeMap<&str, Vec<(&str, String)>> =
        every.iter().map(|id| (*id, sources_of(ask, id))).collect();
    Export {
        lots,
        categories: exportable
            .iter()
            .map(|section| Category {
                id: section.id,
                label: text(section.label),
            })
            .collect(),
        tabs: vec![
            Tab {
                label: text("anx_exp_tab_export"),
                href: None,
            },
            Tab {
                label: text("anx_tab_alerts"),
                href: Some(ask.settings.href("alerts", &[])),
            },
            Tab {
                label: text("anx_tab_reports"),
                href: Some(ask.settings.href("reports", &[])),
            },
        ],
        formats: [("xlsx", "Excel"), ("csv", "CSV"), ("pdf", "PDF")]
            .into_iter()
            .map(|(value, label)| Format {
                value,
                label: label.to_string(),
            })
            .chain([Format {
                value: "png",
                label: text("anx_exp_images"),
            }])
            .collect(),
        category: section.id,
        sources: written(&sources),
        shown: written(&parts_of_open_view(ask, section, view)),
    }
}
