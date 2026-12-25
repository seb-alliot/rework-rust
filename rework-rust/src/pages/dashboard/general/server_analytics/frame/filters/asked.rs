//! What the address asks for: the period and the way the chart is shown.
use runique::prelude::*;

/// The address, as the page left it.
#[derive(Deserialize, Default)]
pub struct Asked {
    pub(super) period: Option<String>,
    pub(super) from: Option<String>,
    pub(super) to: Option<String>,
    pub(super) compare: Option<String>,
    pub(super) channel: Option<String>,
    pub(super) role: Option<String>,
    #[serde(rename = "type")]
    pub(super) kind: Option<String>,
    pub(super) tag: Option<String>,
    pub(super) tenure: Option<String>,
    pub(super) nostaff: Option<String>,
    pub(super) bots: Option<String>,
    pub(super) metric: Option<String>,
    pub(super) step: Option<String>,
    pub(super) view: Option<String>,
    pub(super) smooth: Option<String>,
    pub(super) forecast: Option<String>,
    /// The ranking whose whole list is open.
    pub(super) all: Option<String>,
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
    pub(super) fn of(asked: Option<&str>) -> Self {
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

pub(super) fn filled(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.trim().is_empty())
}

pub(super) fn is_on(value: Option<&String>) -> bool {
    value.is_some_and(|value| value == "1")
}
