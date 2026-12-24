//! Who the member speaks with, and how risky they are.
use runique::prelude::*;

use super::bot_answers::Statistics;
use crate::SUMMARY;
use page_server_analytics::member_views::member_curve::{self, ChartCard, Days, Shown};
use pages_core::dashboard::shared::{
    page::page_links::channel_sheet,
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{number, text, text_with},
};

const MOST_RELATIONS: usize = 6;

const HIGH_RISK: i64 = 60;

const SOME_RISK: i64 = 30;

/// The card of the risk, under the identity.
#[derive(Serialize)]
pub struct RiskCard {
    pub(super) level: i64,
    pub(super) label: String,
    pub(super) tone: &'static str,
    detail: String,
}

/// The curve of the messages or of the voice.
#[derive(Serialize)]
pub struct Curve {
    description: String,
    /// `None` when nothing was recorded.
    card: Option<ChartCard>,
}

#[derive(Serialize)]
pub struct Relations {
    channels: Vec<Bar>,
    peers: Vec<ShownPeer>,
}

/// As `components/analytics/bar_list.html` takes it.
#[derive(Serialize)]
struct Bar {
    label: String,
    href: Option<String>,
    value_label: String,
    percent: f64,
    color: &'static str,
}

#[derive(Serialize)]
struct ShownPeer {
    member: ShownMember,
    total: String,
}

impl Statistics {
    pub fn risk_card(&self) -> RiskCard {
        let risk = &self.risk;
        let mut detail = text_with(
            "mp_risk_detail",
            &[
                ("warns", &risk.warn_count.to_string()),
                ("score", &risk.warn_score.to_string()),
            ],
        );
        if let Some(days) = risk.days_since_last_sanction {
            detail.push_str(" · ");
            detail.push_str(&text_with("mp_risk_last", &[("days", &days.to_string())]));
        }
        RiskCard {
            level: risk.risk_level,
            label: match risk.risk_label.as_str() {
                "faible" => text("mp_risk_level_low"),
                "modéré" => text("mp_risk_level_moderate"),
                "élevé" => text("mp_risk_level_high"),
                "critique" => text("mp_risk_level_critical"),
                other => other.to_string(),
            },
            tone: match risk.risk_level {
                HIGH_RISK.. => "danger",
                SOME_RISK.. => "warning",
                _ => "success",
            },
            detail,
        }
    }

    pub fn curve(&self, asked: member_curve::Asked, here: &str) -> Curve {
        let days = &self.activity.daily_trend;
        Curve {
            description: text_with("mp_activity_desc", &[("days", &self.period.to_string())]),
            card: member_curve::curve(
                asked,
                Days {
                    dates: days.iter().map(|day| day.date_key.clone()).collect(),
                    messages: days.iter().map(|day| day.messages).collect(),
                    voice: days.iter().map(|day| day.voice_minutes).collect(),
                    before: None,
                },
                Shown {
                    address: here,
                    kept: vec![("section", SUMMARY.to_string())],
                    messages: "mp_legend_messages",
                    voice: "mp_legend_voice",
                },
            ),
        }
    }

    pub fn relations(&self, guild_id: &str, files: &MemberFiles<'_>) -> Relations {
        let channels = &self.social.top_channels;
        let busiest = channels.iter().map(|channel| channel.count).max();
        let busiest = busiest.unwrap_or_default().max(1) as f64;
        Relations {
            channels: channels
                .iter()
                .take(MOST_RELATIONS)
                .map(|channel| Bar {
                    label: format!("#{}", channel.channel_name),
                    href: channel_sheet(guild_id, &channel.channel_id),
                    value_label: number(channel.count),
                    percent: channel.count as f64 / busiest * 100.0,
                    color: "var(--series-1)",
                })
                .collect(),
            peers: self
                .social
                .top_interlocutors
                .iter()
                .take(MOST_RELATIONS)
                .map(|peer| ShownPeer {
                    member: files.show(
                        &peer.user_id,
                        peer.user_tag.as_deref(),
                        peer.avatar_url.as_deref(),
                    ),
                    total: peer.total.to_string(),
                })
                .collect(),
        }
    }
}
