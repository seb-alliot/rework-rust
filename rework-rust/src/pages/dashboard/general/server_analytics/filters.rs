//! The period and the filters of Analytics, and how the chart is shown: all in
//! the address, kept by every link of the page.
use chrono::{Duration, NaiveDateTime, Utc};
use chrono_tz::Tz;
use runique::prelude::*;

use super::time_series::Step;
use crate::pages::dashboard::shared::{
    page_links::{home_of, link_to},
    translated_texts::{text, text_with},
};

const PRESETS: [u32; 5] = [1, 7, 30, 90, 365];
const USUAL_DAYS: u32 = 30;
const DAY_SECONDS: f64 = 24.0 * 3600.0;
const FIELD_TIME: &str = "%Y-%m-%dT%H:%M";

/// The address, as the page left it.
#[derive(Deserialize, Default)]
pub struct Asked {
    period: Option<String>,
    from: Option<String>,
    to: Option<String>,
    compare: Option<String>,
    channel: Option<String>,
    role: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    tag: Option<String>,
    tenure: Option<String>,
    nostaff: Option<String>,
    bots: Option<String>,
    metric: Option<String>,
    step: Option<String>,
    view: Option<String>,
    smooth: Option<String>,
    forecast: Option<String>,
    /// The ranking whose whole list is open.
    all: Option<String>,
}

impl Asked {
    /// As it is asked, whatever it is.
    pub fn period(&self) -> Option<&str> {
        self.period.as_deref()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Days(u32),
    /// Between two instants; the usual days until they are applied.
    Custom,
}

/// How the curve of a chart is drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChartView {
    Line,
    Bar,
    StackChannel,
    StackCategory,
    Table,
}

impl ChartView {
    fn of(asked: Option<&str>) -> Self {
        match asked {
            Some("bar") => Self::Bar,
            Some("stack-channel") => Self::StackChannel,
            Some("stack-category") => Self::StackCategory,
            Some("table") => Self::Table,
            _ => Self::Line,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Bar => "bar",
            Self::StackChannel => "stack-channel",
            Self::StackCategory => "stack-category",
            Self::Table => "table",
        }
    }

    pub fn is_stacked(self) -> bool {
        matches!(self, Self::StackChannel | Self::StackCategory)
    }
}

/// Another page than Analytics that holds a curve: its address, and what it
/// says already that isn't the curve's.
#[derive(Clone)]
struct Place {
    address: String,
    kept: Vec<(&'static str, String)>,
}

/// What the page shows, read from its address.
#[derive(Clone)]
pub struct Settings {
    guild_id: String,
    /// `None` in Analytics itself.
    place: Option<Place>,
    pub period: Period,
    /// The bounds of a custom period, once applied.
    pub applied: Option<(String, String)>,
    pub compare: bool,
    pub channel: Option<String>,
    pub role: Option<String>,
    pub kind: Option<String>,
    pub tag: Option<String>,
    pub tenure: Option<String>,
    pub exclude_staff: bool,
    pub include_bots: bool,
    /// The most days the free plan reads.
    pub limit: Option<u32>,
    pub metric: Option<String>,
    pub step: Step,
    pub chart_view: ChartView,
    pub smooth: bool,
    pub forecast: bool,
    /// The ranking whose whole list is open; links leave it out.
    pub all: Option<String>,
}

/// A saved view: the tab, the period and the filters of a moment, as the bot
/// keeps them.
#[derive(Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SavedPayload {
    pub tab: String,
    period: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    start: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<String>,
    compare: bool,
    channel: Option<String>,
    role: Option<String>,
    channel_type: Option<String>,
    tag: Option<String>,
    tenure: Option<String>,
    exclude_staff: bool,
    include_bots: bool,
}

fn filled(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.trim().is_empty())
}

fn is_on(value: Option<&String>) -> bool {
    value.is_some_and(|value| value == "1")
}

fn with_params(address: &str, params: &[(&str, String)]) -> String {
    let query: Vec<String> = params
        .iter()
        .map(|(name, value)| format!("{name}={}", urlencoding::encode(value)))
        .collect();
    if query.is_empty() {
        address.to_string()
    } else {
        format!("{address}?{}", query.join("&"))
    }
}

impl Settings {
    pub fn of(asked: Asked, guild_id: &str, limit: Option<u32>) -> Self {
        let mut period = match asked.period.as_deref() {
            Some("custom") => Period::Custom,
            Some(days) => days
                .parse()
                .ok()
                .filter(|days| PRESETS.contains(days))
                .map_or(Period::Days(USUAL_DAYS), Period::Days),
            None => Period::Days(USUAL_DAYS),
        };
        let mut applied = match (filled(asked.from), filled(asked.to)) {
            (Some(from), Some(to)) if period == Period::Custom => Some((from, to)),
            _ => None,
        };
        if let Some(limit) = limit
            && match period {
                Period::Custom => true,
                Period::Days(days) => days > limit,
            }
        {
            period = Period::Days(limit);
            applied = None;
        }
        Self {
            guild_id: guild_id.to_string(),
            place: None,
            period,
            applied,
            compare: asked.compare.as_deref() != Some("0"),
            channel: filled(asked.channel),
            role: filled(asked.role),
            kind: filled(asked.kind),
            tag: filled(asked.tag),
            tenure: filled(asked.tenure),
            exclude_staff: is_on(asked.nostaff.as_ref()),
            include_bots: is_on(asked.bots.as_ref()),
            limit,
            metric: filled(asked.metric),
            step: Step::of(asked.step.as_deref()),
            chart_view: ChartView::of(asked.view.as_deref()),
            smooth: is_on(asked.smooth.as_ref()),
            forecast: is_on(asked.forecast.as_ref()),
            all: filled(asked.all),
        }
    }

    /// The settings of a curve shown by another page, over its own `days`.
    pub fn elsewhere(
        asked: Asked,
        address: &str,
        kept: Vec<(&'static str, String)>,
        days: u32,
    ) -> Self {
        Self {
            place: Some(Place {
                address: address.to_string(),
                kept,
            }),
            period: Period::Days(days),
            applied: None,
            ..Self::of(asked, "", None)
        }
    }

    /// The settings of a sheet that follows the period alone, at its own `address`.
    pub fn at(self, address: &str) -> Self {
        let kept = self.period_params();
        let days = self.days();
        Self {
            place: Some(Place {
                address: address.to_string(),
                kept,
            }),
            period: Period::Days(days),
            applied: None,
            ..self
        }
    }

    pub fn is_custom(&self) -> bool {
        self.applied.is_some()
    }

    /// The days covered, for what only takes a length.
    pub fn days(&self) -> u32 {
        if let Some((from, to)) = &self.applied {
            let read = |at: &str| NaiveDateTime::parse_from_str(at, FIELD_TIME).ok();
            if let (Some(from), Some(to)) = (read(from), read(to)) {
                let span = (to - from).num_seconds() as f64 / DAY_SECONDS;
                return (span.round() as i64 + 1).max(1) as u32;
            }
        }
        match self.period {
            Period::Days(days) => days,
            Period::Custom => USUAL_DAYS,
        }
    }

    /// The period alone, as the bot reads it.
    pub fn period_query(&self) -> String {
        match &self.applied {
            Some((from, to)) => format!(
                "startDate={}&endDate={}",
                urlencoding::encode(from),
                urlencoding::encode(to)
            ),
            None => format!("period={}", self.days()),
        }
    }

    /// The period and every filter, as the bot reads them.
    pub fn query(&self) -> String {
        let mut query = self.period_query();
        for (name, value) in [
            ("channel", &self.channel),
            ("role", &self.role),
            ("channelType", &self.kind),
            ("tag", &self.tag),
            ("tenure", &self.tenure),
        ] {
            if let Some(value) = value {
                query.push_str(&format!("&{name}={}", urlencoding::encode(value)));
            }
        }
        if self.exclude_staff {
            query.push_str("&excludeStaff=1");
        }
        if self.include_bots {
            query.push_str("&includeBots=1");
        }
        query
    }

    /// The filters of a view that follows them all, the period apart.
    pub fn scope_count(&self) -> usize {
        [
            &self.channel,
            &self.role,
            &self.kind,
            &self.tag,
            &self.tenure,
        ]
        .iter()
        .filter(|value| value.is_some())
        .count()
            + usize::from(self.exclude_staff)
    }

    /// The period as the address holds it, nothing for the usual one.
    fn period_params(&self) -> Vec<(&'static str, String)> {
        if let Some(place) = &self.place {
            return place.kept.clone();
        }
        let mut params = match self.period {
            Period::Days(USUAL_DAYS) => Vec::new(),
            Period::Days(days) => vec![("period", days.to_string())],
            Period::Custom => vec![("period", "custom".to_string())],
        };
        if let Some((from, to)) = &self.applied {
            params.push(("from", from.clone()));
            params.push(("to", to.clone()));
        }
        params
    }

    /// The link to `address` over the same period.
    pub fn over_period(&self, address: &str) -> String {
        with_params(address, &self.period_params())
    }

    /// What the address holds, its usual values left out.
    fn params(&self) -> Vec<(&'static str, String)> {
        let mut params = self.period_params();
        if !self.compare {
            params.push(("compare", "0".to_string()));
        }
        for (name, value) in [
            ("channel", &self.channel),
            ("role", &self.role),
            ("type", &self.kind),
            ("tag", &self.tag),
            ("tenure", &self.tenure),
            ("metric", &self.metric),
        ] {
            if let Some(value) = value {
                params.push((name, value.clone()));
            }
        }
        for (name, is_set) in [
            ("nostaff", self.exclude_staff),
            ("bots", self.include_bots),
            ("smooth", self.smooth),
            ("forecast", self.forecast),
        ] {
            if is_set {
                params.push((name, "1".to_string()));
            }
        }
        if self.step != Step::Auto {
            params.push(("step", self.step.id().to_string()));
        }
        if self.chart_view != ChartView::Line {
            params.push(("view", self.chart_view.id().to_string()));
        }
        params
    }

    /// What a view saved now, on `tab`, keeps.
    pub fn saved(&self, tab: &str) -> SavedPayload {
        let (start, end) = self.applied.clone().unzip();
        SavedPayload {
            tab: tab.to_string(),
            period: match self.period {
                Period::Days(days) => days.to_string(),
                Period::Custom => "custom".to_string(),
            },
            start,
            end,
            compare: self.compare,
            channel: self.channel.clone(),
            role: self.role.clone(),
            channel_type: self.kind.clone(),
            tag: self.tag.clone(),
            tenure: self.tenure.clone(),
            exclude_staff: self.exclude_staff,
            include_bots: self.include_bots,
        }
    }

    /// The link that puts a saved view back: its tab, its period when it is
    /// still one, and its filters in place of those of the page.
    pub fn href_of(&self, saved: &SavedPayload) -> String {
        let mut settings = self.clone();
        match (saved.period.as_str(), &saved.start, &saved.end) {
            ("custom", Some(start), Some(end)) => {
                settings.period = Period::Custom;
                settings.applied = Some((start.clone(), end.clone()));
            }
            (days, _, _) => {
                if let Some(days) = days.parse().ok().filter(|days| PRESETS.contains(days)) {
                    settings.period = Period::Days(days);
                    settings.applied = None;
                }
            }
        }
        settings.compare = saved.compare;
        settings.channel = filled(saved.channel.clone());
        settings.role = filled(saved.role.clone());
        settings.kind = filled(saved.channel_type.clone());
        settings.tag = filled(saved.tag.clone());
        settings.tenure = filled(saved.tenure.clone());
        settings.exclude_staff = saved.exclude_staff;
        settings.include_bots = saved.include_bots;
        // What belongs to one chart doesn't follow to another view.
        settings.metric = None;
        settings.all = None;
        settings.href(&saved.tab, &[])
    }

    /// The address of the view `tab`.
    pub fn address(&self, tab: &str) -> String {
        if let Some(place) = &self.place {
            return place.address.clone();
        }
        if tab == "overview" {
            format!("{}/analytics", home_of(&self.guild_id))
        } else {
            format!("{}/analytics/{tab}", home_of(&self.guild_id))
        }
    }

    /// The link to `tab`, with `changes` made to the address: `None` takes a
    /// value out.
    pub fn href(&self, tab: &str, changes: &[(&'static str, Option<String>)]) -> String {
        let mut params = self.params();
        for (name, value) in changes {
            params.retain(|(kept, _)| kept != name);
            if let Some(value) = value {
                params.push((name, value.clone()));
            }
        }
        with_params(&self.address(tab), &params)
    }

    /// The fields a form of the page sends along with its own.
    pub fn kept_fields(&self, own: &[&str]) -> Vec<Field> {
        self.params()
            .into_iter()
            .filter(|(name, _)| !own.contains(name))
            .map(|(name, value)| Field { name, value })
            .collect()
    }

    pub fn period_label(&self) -> String {
        match self.period {
            Period::Days(days) => text(period_text(days)),
            Period::Custom => text("an_period_custom"),
        }
    }
}

fn period_text(days: u32) -> &'static str {
    match days {
        1 => "an_period_24h",
        7 => "an_period_7d",
        90 => "an_period_90d",
        365 => "an_period_365d",
        _ => "an_period_30d",
    }
}

#[derive(Serialize)]
pub struct Field {
    pub name: &'static str,
    pub value: String,
}

/// A link that picks a value, or takes it out when it is already picked.
#[derive(Serialize)]
pub struct Pill {
    label: String,
    href: String,
    active: bool,
}

/// What the bot knows of the server to filter by.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Options {
    categories: Vec<Category>,
    roles: Vec<Role>,
    tags: Vec<Tag>,
}

#[derive(Deserialize)]
struct Category {
    id: Option<String>,
    name: Option<String>,
    #[serde(default)]
    channels: Vec<Channel>,
}

#[derive(Deserialize)]
struct Channel {
    id: String,
    name: String,
    kind: String,
}

#[derive(Deserialize)]
struct Role {
    id: String,
    name: String,
    color: String,
    members: i64,
}

#[derive(Deserialize)]
struct Tag {
    tag: String,
    members: i64,
}

impl Options {
    /// Where a message can be sent: every channel but the voice ones, named
    /// with its category.
    pub fn text_channels(&self) -> Vec<Choice> {
        self.categories
            .iter()
            .flat_map(|category| {
                category
                    .channels
                    .iter()
                    .filter(|channel| channel.kind != "voice")
                    .map(|channel| Choice {
                        id: channel.id.clone(),
                        name: match category.name.as_deref().filter(|name| !name.is_empty()) {
                            Some(category) => format!("#{} · {category}", channel.name),
                            None => format!("#{}", channel.name),
                        },
                        color: None,
                    })
            })
            .collect()
    }

    /// The roles to compare, by their name alone.
    pub fn compare_roles(&self) -> Vec<Choice> {
        self.roles
            .iter()
            .map(|role| Choice {
                id: role.id.clone(),
                name: role.name.clone(),
                color: (role.color != "#000000").then(|| role.color.clone()),
            })
            .collect()
    }

    /// The categories and channels to compare.
    pub fn compare_places(&self) -> Vec<Choice> {
        self.categories
            .iter()
            .flat_map(|category| {
                let folder = category.id.as_ref().map(|id| Choice {
                    id: id.clone(),
                    name: format!(
                        "{} · {}",
                        text("anx_cmp_category"),
                        category.name.as_deref().unwrap_or_default()
                    ),
                    color: None,
                });
                folder
                    .into_iter()
                    .chain(category.channels.iter().map(|channel| Choice {
                        id: channel.id.clone(),
                        name: format!("#{}", channel.name),
                        color: None,
                    }))
            })
            .collect()
    }
}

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
    periods: Vec<Pill>,
    compare: Pill,
    /// The bounds to fill, when the period is custom.
    custom: Option<Custom>,
    /// The free plan's limit, said instead of the filters.
    limit: Option<Limit>,
    scope: Scope,
}

#[derive(Serialize)]
struct Custom {
    action: String,
    from: String,
    to: String,
    kept: Vec<Field>,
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
    pills: Vec<Pill>,
}

impl FilterPanels {
    pub fn of(settings: &Settings, tab: &str, options: &Options, zone: &Tz) -> Self {
        let scope_count = settings.scope_count() + usize::from(settings.include_bots);
        let mut periods: Vec<Pill> = PRESETS
            .iter()
            .filter(|days| settings.limit.is_none_or(|limit| **days <= limit))
            .map(|days| Pill {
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
            periods.push(Pill {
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
            compare: Pill {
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
    fn of(settings: &Settings, tab: &str, options: &Options) -> Self {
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
                        Pill {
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
