//! The parts of the view, as its template reads them.
use runique::prelude::*;

use super::topics::{ChannelTopicRow, TopicRow};
use dashboard_frame::people::shown_members::ShownMember;
use server_analytics_frame::drawing::{chart_card::ChartCard, parts::Bar};
use tools::figures::{charts::Chart, measures::Figure};

/// What `components/analytics/climate.html` shows.
#[derive(Serialize)]
pub struct Climate {
    /// Nothing was analysed: Aegis is off, and where to turn it on.
    pub(super) off_settings: Option<String>,
    /// Nothing was analysed though it is on.
    pub(super) is_empty: bool,
    /// The three models, one shown at a time.
    pub(super) views: Vec<ViewChoice>,
    pub(super) card: Option<ChartCard>,
    pub(super) figures: Vec<Figure>,
    pub(super) emotions: Option<Chart>,
    pub(super) mix: Vec<Mood>,
    pub(super) mix_label: String,
    pub(super) hours: Vec<String>,
    pub(super) heat: Vec<HeatRow>,
    pub(super) channels: Vec<ChannelRow>,
    pub(super) members: Vec<MemberRow>,
    pub(super) kinds: Vec<Bar>,
    pub(super) statuses: Vec<Bar>,
    pub(super) moods: Vec<ChannelMood>,
    pub(super) topics: Vec<TopicRow>,
    pub(super) channel_topics: Vec<ChannelTopicRow>,
}

#[derive(Serialize)]
pub(super) struct ViewChoice {
    pub(super) value: &'static str,
    pub(super) label: String,
}

/// The main emotion of a channel.
#[derive(Serialize)]
pub(super) struct ChannelMood {
    pub(super) name: String,
    pub(super) label: String,
    pub(super) color: &'static str,
}

#[derive(Serialize)]
pub(super) struct Mood {
    pub(super) label: String,
    pub(super) color: &'static str,
    pub(super) share: f64,
    pub(super) share_label: String,
}

#[derive(Serialize)]
pub(super) struct HeatRow {
    pub(super) day: String,
    pub(super) cells: Vec<HeatCell>,
}

#[derive(Serialize)]
pub(super) struct HeatCell {
    /// How much of the error colour fills it, in percent; none when calm.
    pub(super) strength: Option<i64>,
    pub(super) is_strong: bool,
    pub(super) title: String,
}

#[derive(Serialize)]
pub(super) struct ChannelRow {
    pub(super) name: String,
    /// The length of its bar, in percent.
    pub(super) bar: f64,
    pub(super) toxic: String,
    pub(super) analyzed: String,
    pub(super) rate: String,
    pub(super) is_high: bool,
    pub(super) average: String,
    pub(super) spark: Option<String>,
}

#[derive(Serialize)]
pub(super) struct MemberRow {
    pub(super) rank: usize,
    pub(super) member: ShownMember,
    pub(super) rate: String,
    pub(super) toxic: String,
}
