//! What the bot answers about the staff.
use std::collections::HashMap;

use runique::prelude::*;

use super::{discipline::meter::Meter, grades_and_poles::organisation::Pole};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// Warnings before losing a grade, when the server chose none.
const USUAL_THRESHOLD: i64 = 3;
const USUAL_BLACKLIST: i64 = 5;

/// `/staff/members`.
#[derive(Deserialize)]
pub struct Members {
    pub members: Vec<Member>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub user_id: String,
    pub grade: String,
    pub username: Option<String>,
    display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub suspended_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub is_tutor: bool,
    /// Those in force; none for who doesn't see the discipline.
    #[serde(default)]
    pub warnings: Vec<WarningInForce>,
    #[serde(default)]
    pub blacklist_entries: Vec<BlacklistEntry>,
    pub user_tag: Option<String>,
    pub suspended_reason: Option<String>,
    pub joined_staff_at: Option<DateTime<Utc>>,
    pub current_role_started_at: Option<DateTime<Utc>>,
    /// Their grade in each pole they were put in.
    #[serde(default)]
    pub hierarchy_grades: Vec<PoleGrade>,
    pub general_clearance_id: Option<String>,
    /// The level of a pole, by the id of the pole.
    pub pole_clearances: Option<HashMap<String, String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WarningInForce {
    #[serde(default)]
    pub reason: String,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoleGrade {
    pub hierarchy_id: String,
    pub grade: String,
    pub joined_at: Option<DateTime<Utc>>,
    pub hierarchy: Option<Pole>,
}

/// Without its reason for who doesn't see the discipline.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlacklistEntry {
    pub reason: Option<String>,
    pub end_date: Option<DateTime<Utc>>,
}

impl Member {
    pub fn name(&self) -> String {
        name_of(self.display_name.as_deref(), self.username.as_deref())
    }

    /// What Discord calls them.
    pub fn handle(&self) -> String {
        let known = [&self.username, &self.user_tag].into_iter().flatten();
        let handle = known.into_iter().find(|name| !name.is_empty());
        format!("@{}", handle.unwrap_or(&self.user_id))
    }

    pub fn warnings(&self) -> i64 {
        self.warnings.len() as i64
    }

    pub fn is_blacklisted(&self) -> bool {
        !self.blacklist_entries.is_empty()
    }
}

pub fn name_of(display_name: Option<&str>, username: Option<&str>) -> String {
    [display_name, username]
        .into_iter()
        .flatten()
        .find(|name| !name.is_empty())
        .map_or_else(|| text("sm_unknown_user"), str::to_string)
}

/// `/staff/config`.
#[derive(Deserialize)]
pub struct ConfigAnswer {
    pub config: Config,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    warns_to_demote: Option<i64>,
    warns_to_blacklist: Option<i64>,
    blacklist_permanent_by_default: Option<bool>,
    action_mode: Option<String>,
    demote_remove_all_roles: Option<bool>,
    pub base_staff_role_id: Option<String>,
    pub test_staff_role_id: Option<String>,
    pub former_staff_role_id: Option<String>,
    pub staff_announcement_channel_id: Option<String>,
    pub meeting_announcement_channel_id: Option<String>,
    pub meeting_voice_channel_id: Option<String>,
}

impl Config {
    /// 0 for never.
    pub fn warns_to_demote(&self) -> i64 {
        self.warns_to_demote.unwrap_or(USUAL_THRESHOLD)
    }

    pub fn warns_to_blacklist(&self) -> i64 {
        self.warns_to_blacklist.unwrap_or(USUAL_BLACKLIST)
    }

    pub fn is_blacklist_permanent(&self) -> bool {
        self.blacklist_permanent_by_default.unwrap_or(true)
    }

    /// The bot applies the sanctions without asking.
    pub fn is_automatic(&self) -> bool {
        self.action_mode.as_deref() == Some("auto")
    }

    pub fn removes_all_roles(&self) -> bool {
        self.demote_remove_all_roles.unwrap_or(true)
    }

    /// The one the meters are drawn with.
    pub fn threshold(&self) -> i64 {
        match self.warns_to_demote() {
            0 => USUAL_THRESHOLD,
            threshold => threshold,
        }
    }

    pub fn meter(&self, count: i64) -> Meter {
        Meter::of(count, self.threshold())
    }

    /// One more warning, or none, and the member loses a grade.
    pub fn is_near(&self, member: &Member) -> bool {
        member.warnings() > 0 && member.warnings() >= self.threshold() - 1
    }
}

/// `/leadership`: how active each member of the staff is.
#[derive(Deserialize)]
pub struct Leadership {
    pub metrics: Vec<Metric>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    pub staff_user_id: String,
    /// Messages by day.
    pub avg30d: f64,
    pub avg7d: f64,
    pub progression_score: i64,
    pub has_inactivity_alert: bool,
}

/// `/staff/polls`.
#[derive(Deserialize)]
pub struct Polls {
    pub polls: Vec<Poll>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Poll {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    status: String,
    pub closes_at: Option<DateTime<Utc>>,
    pub author: Option<Author>,
    pub options: Vec<PollOption>,
    #[serde(default)]
    pub votes: Vec<Vote>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Author {
    pub username: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Deserialize)]
pub struct PollOption {
    pub id: String,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vote {
    pub option_id: String,
    weight: Option<f64>,
    staff_member: Option<Voter>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Voter {
    user_id: String,
}

impl Vote {
    pub fn weight(&self) -> f64 {
        self.weight.filter(|weight| *weight != 0.0).unwrap_or(1.0)
    }
}

impl Poll {
    pub fn is_closed(&self) -> bool {
        self.status == "CLOSED" || self.closes_at.is_some_and(|end| end < Utc::now())
    }

    pub fn vote_of(&self, user_id: &str) -> Option<&Vote> {
        self.votes.iter().find(|vote| {
            vote.staff_member
                .as_ref()
                .is_some_and(|voter| voter.user_id == user_id)
        })
    }
}
