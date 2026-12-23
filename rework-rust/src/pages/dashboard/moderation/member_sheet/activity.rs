//! What the member weighs on the server over 90 days: `/members/{id}/summary`,
//! as the figures, the curve, the risk, the signals and the relations of the
//! sheet show it.
use runique::prelude::*;

use super::{SUMMARY, climate::Climate};
use crate::pages::dashboard::{
    general::server_analytics::member_curve::{self, ChartCard, Days, Shown},
    shared::{
        page_links::channel_sheet,
        shown_members::{MemberFiles, ShownMember},
        translated_texts::{decimal, number, text, text_with},
    },
};

const MOST_RELATIONS: usize = 6;
const HIGH_RISK: i64 = 60;
const SOME_RISK: i64 = 30;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub summary: Option<Summary>,
    pub insights: Option<Statistics>,
    pub climate: Option<Climate>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Summary {
    level: Option<Level>,
    reputation: Reputation,
    economy: Option<Wallet>,
    invites: Invites,
    support: Support,
    community: Community,
    signals: Vec<Signal>,
}

#[derive(Deserialize)]
struct Level {
    level: i64,
    xp: i64,
    rank: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Reputation {
    received: i64,
    given: i64,
}

#[derive(Deserialize)]
struct Wallet {
    balance: i64,
    rank: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Invites {
    total: i64,
    still_here: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Support {
    tickets: i64,
    open_tickets: i64,
    average_rating: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Community {
    suggestions: i64,
    forms: i64,
    giveaway_wins: i64,
}

#[derive(Deserialize)]
struct Signal {
    key: String,
    label: String,
    tone: String,
    count: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Statistics {
    period: i64,
    activity: Activity,
    risk: Risk,
    social: Social,
    ranking: Ranking,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Activity {
    daily_trend: Vec<Day>,
    active_days: i64,
    current_streak: i64,
    longest_streak: i64,
    total_messages: i64,
    total_voice_minutes: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    date_key: String,
    messages: f64,
    voice_minutes: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Risk {
    warn_count: i64,
    warn_score: i64,
    risk_level: i64,
    risk_label: String,
    days_since_last_sanction: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Social {
    top_channels: Vec<Channel>,
    top_interlocutors: Vec<Peer>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Channel {
    channel_id: String,
    channel_name: String,
    count: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Peer {
    user_id: String,
    user_tag: Option<String>,
    avatar_url: Option<String>,
    total: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Ranking {
    total_ranked_members: i64,
    messages: Standing,
    voice: Standing,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Standing {
    rank: Option<i64>,
}

/// What deserves the staff's attention, said in a few words.
#[derive(Serialize)]
pub struct Chip {
    label: String,
    icon: &'static str,
    tone: &'static str,
}

/// The card of the risk, under the identity.
#[derive(Serialize)]
pub struct RiskCard {
    level: i64,
    label: String,
    tone: &'static str,
    detail: String,
}

/// As `components/analytics/kpi_tile.html` takes it.
#[derive(Serialize)]
pub struct Tile {
    label: String,
    value: String,
    hint: String,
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

impl Summary {
    pub fn chips(&self) -> Vec<Chip> {
        self.signals
            .iter()
            .map(|signal| Chip {
                label: signal.said(),
                icon: if signal.tone == "info" {
                    "info"
                } else {
                    "alert-triangle"
                },
                tone: match signal.tone.as_str() {
                    "danger" => "danger",
                    "warning" => "warning",
                    _ => "neutral",
                },
            })
            .collect()
    }
}

impl Signal {
    /// In the reader's language when its key is known, else as it came.
    fn said(&self) -> String {
        let (name, needs_count) = match self.key.as_str() {
            "active_sanction" => ("mps_active_sanction", true),
            "suspected_alt" => ("mps_suspected_alt", false),
            "reports" => ("mps_reports", true),
            "warns" => ("mps_warns", true),
            "young_account" => ("mps_young_account", true),
            "linked" => ("mps_linked", true),
            "rejoins" => ("mps_rejoins", true),
            "invite_churn" => ("mps_invite_churn", false),
            _ => return self.label.clone(),
        };
        match self.count {
            None if needs_count => self.label.clone(),
            count => text_with(name, &[("count", &count.unwrap_or_default().to_string())]),
        }
    }
}

/// The figures « En bref ». `recorded`: the messages of the profile, for a
/// member without statistics.
pub fn tiles(
    summary: Option<Summary>,
    statistics: Option<&Statistics>,
    recorded: i64,
) -> Vec<Tile> {
    let summary = summary.unwrap_or_default();
    let nothing = Statistics::default();
    let known = statistics.unwrap_or(&nothing);
    let (activity, ranking) = (&known.activity, &known.ranking);
    let count = |name: &str, value: i64| text_with(name, &[("count", &value.to_string())]);
    let messages = statistics.map_or(recorded, |known| known.activity.total_messages);
    let voice_hours = (activity.total_voice_minutes / 6.0).round() / 10.0;
    let support = &summary.support;
    let community = &summary.community;
    let tiles = [
        Some(Tile::new(
            "mp_messages_90",
            number(messages),
            ranked(ranking.messages.rank, ranking.total_ranked_members),
        )),
        Some(Tile::new(
            "mp_voice_90",
            format!("{} h", decimal(voice_hours, 1)),
            ranked(ranking.voice.rank, 0),
        )),
        Some(Tile::new(
            "mp_active_days",
            activity.active_days.to_string(),
            text_with(
                "mp_streak",
                &[
                    ("current", &activity.current_streak.to_string()),
                    ("best", &activity.longest_streak.to_string()),
                ],
            ),
        )),
        summary.level.map(|level| {
            Tile::new(
                "mp_level",
                level.level.to_string(),
                format!("{} XP · {}", number(level.xp), ranked(level.rank, 0)),
            )
        }),
        Some(Tile::new(
            "mp_reputation",
            summary.reputation.received.to_string(),
            count("mp_rep_given", summary.reputation.given),
        )),
        summary
            .economy
            .map(|wallet| Tile::new("mp_balance", number(wallet.balance), ranked(wallet.rank, 0))),
        Some(Tile::new(
            "mp_invites",
            summary.invites.total.to_string(),
            count("mp_invites_stayed", summary.invites.still_here),
        )),
        Some(Tile::new(
            "mp_tickets",
            support.tickets.to_string(),
            match support.average_rating {
                Some(rating) => text_with("mp_tickets_rating", &[("rating", &decimal(rating, 2))]),
                None if support.open_tickets > 0 => count("mp_tickets_open", support.open_tickets),
                None => String::new(),
            },
        )),
        Some(Tile::new(
            "mp_contributions",
            (community.suggestions + community.forms).to_string(),
            count("mp_giveaways_won", community.giveaway_wins),
        )),
    ];
    tiles.into_iter().flatten().collect()
}

impl Tile {
    fn new(label: &str, value: String, hint: String) -> Self {
        Self {
            label: text(label),
            value,
            hint,
        }
    }
}

/// `12ᵉ sur 340`, or `12ᵉ` without a total; nothing for who isn't ranked.
fn ranked(rank: Option<i64>, total: i64) -> String {
    match rank {
        None | Some(0) => String::new(),
        Some(rank) if total > 0 => text_with(
            "mp_rank_of",
            &[("rank", &rank.to_string()), ("total", &number(total))],
        ),
        Some(rank) => text_with("mp_rank", &[("rank", &rank.to_string())]),
    }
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
