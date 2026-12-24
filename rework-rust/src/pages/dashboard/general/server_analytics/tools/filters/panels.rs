//! The panels that pick a period, channels and roles.
use chrono::{Duration, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Field, Options, USUAL_DAYS,
    asked::Period,
    settings::{Settings, period_text},
};
use pages_core::dashboard::shared::{
    page::{filter_links::FilterLink, page_links::link_to},
    writing::translated_texts::{text, text_with},
};

pub(super) const PRESETS: [u32; 5] = [1, 7, 30, 90, 365];

pub(super) const FIELD_TIME: &str = "%Y-%m-%dT%H:%M";

/// A choice of `components/forms/searchable_select.html`.
#[derive(Serialize, Clone)]
pub struct Choice {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
}

/// The two panels the bar of the page opens: the period, and the filters.
#[derive(Serialize)]
pub struct FilterPanels {
    period_label: String,
    filters_label: String,
    periods: Vec<FilterLink>,
    pub(super) compare: FilterLink,
    /// The bounds to fill, when the period is custom.
    custom: Option<Custom>,
    /// The free plan's limit, said instead of the filters.
    limit: Option<Limit>,
    scope: Scope,
}

#[derive(Serialize)]
pub(super) struct Custom {
    action: String,
    pub(super) from: String,
    pub(super) to: String,
    pub(super) kept: Vec<Field>,
}

#[derive(Serialize)]
struct Limit {
    text: String,
    offers: String,
}

#[derive(Serialize)]
struct Scope {
    action: String,
    kept: Vec<Field>,
    channels: Vec<Choice>,
    channel: String,
    roles: Vec<Choice>,
    role: String,
    choices: Vec<ShortChoice>,
    exclude_staff: bool,
    include_bots: bool,
    /// Takes the filters out, the bots apart.
    clear: Option<String>,
}

#[derive(Serialize)]
struct ShortChoice {
    label: String,
    pills: Vec<FilterLink>,
}

impl FilterPanels {
    pub fn of(settings: &Settings, tab: &str, options: &Options, zone: &Tz) -> Self {
        let scope_count = settings.scope_count() + usize::from(settings.include_bots);
        let mut periods: Vec<FilterLink> = PRESETS
            .iter()
            .filter(|days| settings.limit.is_none_or(|limit| **days <= limit))
            .map(|days| FilterLink {
                label: text(period_text(*days)),
                href: settings.href(
                    tab,
                    &[
                        ("period", Some(days.to_string())),
                        ("from", None),
                        ("to", None),
                    ],
                ),
                active: settings.period == Period::Days(*days),
            })
            .collect();
        if settings.limit.is_none() {
            periods.push(FilterLink {
                label: text("an_period_custom"),
                href: settings.href(tab, &[("period", Some("custom".to_string()))]),
                active: settings.period == Period::Custom,
            });
        }
        Self {
            period_label: settings.period_label(),
            filters_label: if scope_count > 0 {
                text_with("anx_filters_count", &[("count", &scope_count.to_string())])
            } else {
                text("anx_filters")
            },
            periods,
            compare: FilterLink {
                label: text("anx_filter_compare"),
                href: settings.href(
                    tab,
                    &[("compare", (settings.compare).then(|| "0".to_string()))],
                ),
                active: settings.compare,
            },
            custom: (settings.period == Period::Custom).then(|| {
                let (from, to) = settings.applied.clone().unwrap_or_else(|| {
                    let now = Utc::now().with_timezone(zone).naive_local();
                    let start = now - Duration::days(i64::from(USUAL_DAYS));
                    (
                        start.format(FIELD_TIME).to_string(),
                        now.format(FIELD_TIME).to_string(),
                    )
                });
                Custom {
                    action: settings.address(tab),
                    from,
                    to,
                    kept: settings.kept_fields(&["period", "from", "to"]),
                }
            }),
            limit: settings.limit.map(|days| Limit {
                text: text_with("afb_free_limit", &[("days", &days.to_string())]),
                offers: link_to(&settings.guild_id, "/billing"),
            }),
            scope: Scope::of(settings, tab, options),
        }
    }
}

impl Scope {
    pub(super) fn of(settings: &Settings, tab: &str, options: &Options) -> Self {
        let channels = options
            .categories
            .iter()
            .flat_map(|category| {
                let folder = category.id.as_ref().map(|id| Choice {
                    id: id.clone(),
                    name: text_with(
                        "anx_filter_category_option",
                        &[("name", category.name.as_deref().unwrap_or_default())],
                    ),
                    color: None,
                });
                folder
                    .into_iter()
                    .chain(category.channels.iter().map(|channel| Choice {
                        id: channel.id.clone(),
                        name: if channel.kind == "voice" {
                            channel.name.clone()
                        } else {
                            format!("#{}", channel.name)
                        },
                        color: None,
                    }))
            })
            .collect();
        let roles = options
            .roles
            .iter()
            .map(|role| Choice {
                id: role.id.clone(),
                name: text_with(
                    "anx_filter_role_option",
                    &[("name", &role.name), ("count", &role.members.to_string())],
                ),
                color: (role.color != "#000000").then(|| role.color.clone()),
            })
            .collect();
        let pills =
            |name: &'static str, current: &Option<String>, values: Vec<(String, String)>| {
                values
                    .into_iter()
                    .map(|(value, label)| {
                        let active = current.as_deref() == Some(value.as_str());
                        FilterLink {
                            label,
                            href: settings.href(tab, &[(name, (!active).then_some(value))]),
                            active,
                        }
                    })
                    .collect::<Vec<_>>()
            };
        let named = |values: &[(&str, &str)]| {
            values
                .iter()
                .map(|(value, label)| ((*value).to_string(), text(label)))
                .collect::<Vec<_>>()
        };
        let mut tags: Vec<(String, String)> = options
            .tags
            .iter()
            .map(|tag| (tag.tag.clone(), format!("{} ({})", tag.tag, tag.members)))
            .collect();
        if !tags.is_empty() {
            tags.push(("none".to_string(), text("anx_filter_tag_none")));
        }
        let choices = [
            ShortChoice {
                label: text("anx_filter_channel_type"),
                pills: pills(
                    "type",
                    &settings.kind,
                    named(&[
                        ("text", "anx_filter_type_text"),
                        ("voice", "anx_filter_type_voice"),
                        ("forum", "anx_filter_type_forum"),
                    ]),
                ),
            },
            ShortChoice {
                label: text("anx_filter_tenure"),
                pills: pills(
                    "tenure",
                    &settings.tenure,
                    named(&[
                        ("7d", "anx_filter_tenure_7d"),
                        ("30d", "anx_filter_tenure_30d"),
                        ("6m", "anx_filter_tenure_6m"),
                        ("older", "anx_filter_tenure_older"),
                    ]),
                ),
            },
            ShortChoice {
                label: text("anx_filter_tag"),
                pills: pills("tag", &settings.tag, tags),
            },
        ]
        .into_iter()
        .filter(|choice| !choice.pills.is_empty())
        .collect();
        Self {
            action: settings.address(tab),
            kept: settings.kept_fields(&["channel", "role", "nostaff", "bots"]),
            channels,
            channel: settings.channel.clone().unwrap_or_default(),
            roles,
            role: settings.role.clone().unwrap_or_default(),
            choices,
            exclude_staff: settings.exclude_staff,
            include_bots: settings.include_bots,
            clear: (settings.scope_count() > 0).then(|| {
                settings.href(
                    tab,
                    &[
                        ("channel", None),
                        ("role", None),
                        ("type", None),
                        ("tag", None),
                        ("tenure", None),
                        ("nostaff", None),
                    ],
                )
            }),
        }
    }
}
