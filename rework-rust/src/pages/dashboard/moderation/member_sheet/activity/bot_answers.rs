//! What the bot answers about the activity of a member.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::Chip;
use crate::{
    climate::Climate,
    key_dates::{KeyDate, ShownDate},
};
use tools::writing::translated_texts::text_with;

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
    pub(super) level: Option<Level>,
    pub(super) reputation: Reputation,
    pub(super) economy: Option<Wallet>,
    pub(super) invites: Invites,
    pub(super) support: Support,
    pub(super) community: Community,
    signals: Vec<Signal>,
    #[serde(rename = "keyDates")]
    key_dates: Vec<KeyDate>,
}

#[derive(Deserialize)]
pub(super) struct Level {
    pub(super) level: i64,
    pub(super) xp: i64,
    pub(super) rank: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Reputation {
    pub(super) received: i64,
    pub(super) given: i64,
}

#[derive(Deserialize)]
pub(super) struct Wallet {
    pub(super) balance: i64,
    pub(super) rank: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Invites {
    pub(super) total: i64,
    pub(super) still_here: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Support {
    pub(super) tickets: i64,
    pub(super) open_tickets: i64,
    pub(super) average_rating: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Community {
    pub(super) suggestions: i64,
    pub(super) forms: i64,
    pub(super) giveaway_wins: i64,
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
    pub(super) period: i64,
    pub(super) activity: Activity,
    pub(super) risk: Risk,
    pub(super) social: Social,
    pub(super) ranking: Ranking,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Activity {
    pub(super) daily_trend: Vec<Day>,
    pub(super) active_days: i64,
    pub(super) current_streak: i64,
    pub(super) longest_streak: i64,
    pub(super) total_messages: i64,
    pub(super) total_voice_minutes: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Day {
    pub(super) date_key: String,
    pub(super) messages: f64,
    pub(super) voice_minutes: f64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Risk {
    pub(super) warn_count: i64,
    pub(super) warn_score: i64,
    pub(super) risk_level: i64,
    pub(super) risk_label: String,
    pub(super) days_since_last_sanction: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Social {
    pub(super) top_channels: Vec<Channel>,
    pub(super) top_interlocutors: Vec<Peer>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Channel {
    pub(super) channel_id: String,
    pub(super) channel_name: String,
    pub(super) count: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Peer {
    pub(super) user_id: String,
    pub(super) user_tag: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) total: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Ranking {
    pub(super) total_ranked_members: i64,
    pub(super) messages: Standing,
    pub(super) voice: Standing,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Standing {
    pub(super) rank: Option<i64>,
}

impl Summary {
    pub fn key_dates(&self, zone: &Tz) -> Vec<ShownDate> {
        self.key_dates.iter().map(|date| date.shown(zone)).collect()
    }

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
