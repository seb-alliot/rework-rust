//! Messages and Voice of Activity: the curve card, then the ranking of the
//! channels. With `members`, the same block opens the Members category: active
//! members, volume per active one and the rankings of the members. Everything
//! follows the filters; the notes on the curve follow the period.
use runique::prelude::*;

use super::rankings::{self, Dimension, FIRST, Ranking, TopList};
use dashboard_frame::people::shown_members::MemberFiles;
use guild_analytics::activity::activity_by_day;
use server_analytics_frame::{
    answers::{Activity, Legacy},
    drawing::chart_card::{ChartCard, SERIES, written_minutes, written_number},
    overview::{Ask, activity_card, read_annotations, read_legacy, read_on_demand},
};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::tiles::KpiTile,
    writing::translated_texts::text,
};

/// What `components/analytics/traffic.html` shows.
#[derive(Serialize)]
pub struct Traffic {
    /// The server keeps no voice time.
    voice_unavailable: bool,
    card: Option<ChartCard>,
    /// The sessions and the busiest hour of voice, read by the period alone.
    voice_tiles: Vec<KpiTile>,
    tops: Vec<TopList>,
}

/// `kind`: `messages`, `voice` or `members`. `None` when it couldn't be read.
pub async fn load(ask: &Ask<'_>, kind: &'static str, members: &MemberFiles<'_>) -> Option<Traffic> {
    let is_voice = kind == "voice";
    let activity_path = format!("/analytics/activity?{}", ask.settings.query());
    let legacy = async {
        if is_voice {
            read_legacy(ask).await
        } else {
            None
        }
    };
    let (activity, annotations, legacy) = tokio::join!(
        read_answer::<Activity>(async {
            activity_by_day::read(
                ask.visit.engine(),
                ask.visit.member.clone(),
                query_in(&activity_path)?,
            )
            .await
        }),
        read_annotations(ask),
        legacy,
    );
    let activity = activity?;
    if is_voice && !activity.voice_available {
        return Some(Traffic {
            voice_unavailable: true,
            card: None,
            voice_tiles: Vec::new(),
            tops: Vec::new(),
        });
    }
    let ids: &[&str] = match kind {
        "voice" => &["voice"],
        "members" => &["active", "per-active", "voice-per-active"],
        _ => &["messages", "net-joins"],
    };
    let card = activity_card(ask, &activity, &annotations, kind, ids);
    if kind == "members" {
        let messages = rankings::load(ask, kind, members, &MEMBERS_BY_MESSAGES);
        let voice = async {
            if activity.voice_available {
                Some(rankings::load(ask, kind, members, &MEMBERS_BY_VOICE).await)
            } else {
                None
            }
        };
        let ((hourly, breakdown), messages, voice) =
            tokio::join!(read_on_demand(ask, card.needs()), messages, voice);
        return Some(Traffic {
            voice_unavailable: false,
            card: card.draw(hourly, breakdown),
            voice_tiles: Vec::new(),
            tops: std::iter::once(messages).chain(voice).collect(),
        });
    }
    let ranking = Ranking {
        id: if is_voice {
            "top-channels-voice"
        } else {
            "top-channels-messages"
        },
        title: if is_voice {
            "anx_top_channels_voice"
        } else {
            "anx_top_channels_messages"
        },
        description: FOLLOWS_FILTERS,
        icon: if is_voice { "mic" } else { "messages-square" },
        dimension: Dimension::Channels,
        metric: kind,
        color: if is_voice { SERIES[2] } else { SERIES[0] },
        written: if is_voice {
            written_minutes
        } else {
            written_number
        },
        rows: FIRST,
    };
    let ((hourly, breakdown), top) = tokio::join!(
        read_on_demand(ask, card.needs()),
        rankings::load(ask, kind, members, &ranking),
    );
    Some(Traffic {
        voice_unavailable: false,
        card: card.draw(hourly, breakdown),
        voice_tiles: if is_voice {
            voice_tiles(legacy.as_ref())
        } else {
            Vec::new()
        },
        tops: vec![top],
    })
}

/// What a ranking says under its title.
const FOLLOWS_FILTERS: &str = "anx_top_follows_filters";

/// The members who wrote the most, in the Members category.
const MEMBERS_BY_MESSAGES: Ranking = Ranking {
    id: "top-members-messages",
    title: "anx_top_members_messages",
    description: FOLLOWS_FILTERS,
    icon: "users",
    dimension: Dimension::Members,
    metric: "messages",
    color: SERIES[0],
    written: written_number,
    rows: FIRST,
};

/// The members who spoke the longest, when the server keeps voice time.
const MEMBERS_BY_VOICE: Ranking = Ranking {
    id: "top-members-voice",
    title: "anx_top_members_voice",
    description: FOLLOWS_FILTERS,
    icon: "mic",
    dimension: Dimension::Members,
    metric: "voice",
    color: SERIES[2],
    written: written_minutes,
    rows: FIRST,
};

/// Only the old answer carries the sessions and the crowd: « – » without it.
fn voice_tiles(legacy: Option<&Legacy>) -> Vec<KpiTile> {
    let (sessions, peak) = legacy.map_or_else(
        || ("–".to_string(), "–".to_string()),
        |legacy| {
            let days = &legacy.daily_trend;
            let sessions: f64 = days.iter().map(|day| day.voice_sessions).sum();
            let peak = days.iter().map(|day| day.peak_voice).fold(0.0, f64::max);
            (written_number(sessions), written_number(peak))
        },
    );
    vec![
        KpiTile {
            label: text("anx_kpi_voice_sessions"),
            value: sessions,
            hint: text("anx_period_only_note"),
        },
        KpiTile {
            label: text("anx_kpi_peak_voice"),
            value: peak,
            hint: text("anx_kpi_peak_voice_hint"),
        },
    ]
}
