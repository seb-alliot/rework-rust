//! What the bot answers about an event that is running: the event with those
//! who play it, its statistics, its registrations and its tournament.
mod statistics;
mod tournament;

use runique::prelude::{serde_json::Value, *};

pub use statistics::{Given, Registration, RegistrationsAnswer, Stats, StatsAnswer};
pub use tournament::{Entrant, Match, Stage, Tournament, TournamentAnswer};

/// The most people a custom event takes: `customEvents/policy.ts` of the bot.
const MOST_ENTRIES: i64 = 1000;

/// `/events/{id}`.
#[derive(Deserialize)]
pub struct Answer {
    pub event: Option<Event>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    #[serde(default)]
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub form_id: Option<String>,
    #[serde(default)]
    config: Value,
    pub custom_form: Option<CustomForm>,
    #[serde(default)]
    pub questions: Vec<Question>,
    #[serde(default)]
    pub ctf_challenges: Vec<Value>,
    #[serde(default)]
    pub participants: Vec<Participant>,
}

#[derive(Deserialize)]
pub struct CustomForm {
    pub name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    options: Value,
    pub correct_option_index: Option<i64>,
    pub image_url: Option<String>,
    #[serde(default)]
    status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Participant {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub username: Option<String>,
    #[serde(default)]
    pub score: i64,
    pub last_solve_at: Option<DateTime<Utc>>,
    pub profile: Option<Profile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

/// The first name that isn't empty.
pub fn first_name<'a>(names: &[&'a Option<String>]) -> Option<&'a str> {
    names
        .iter()
        .filter_map(|name| name.as_deref())
        .find(|name| !name.is_empty())
}

impl Event {
    /// A button and a form to sign up, an announcement on Discord.
    pub fn has_registrations(&self) -> bool {
        matches!(self.kind.as_str(), "CUSTOM" | "TOURNAMENT")
    }

    /// An advent calendar or an egg hunt: only a ranking to follow.
    pub fn is_seasonal(&self) -> bool {
        matches!(self.kind.as_str(), "ADVENT" | "EGG_HUNT")
    }

    pub fn is_over(&self) -> bool {
        matches!(self.status.as_str(), "COMPLETED" | "CANCELLED")
    }

    /// The places of a custom event; 0 when they aren't counted.
    pub fn most_entries(&self) -> i64 {
        if self.kind != "CUSTOM" {
            return 0;
        }
        let asked = match &self.config["maxEntries"] {
            Value::Number(number) => number.as_f64(),
            Value::String(written) => written.trim().parse().ok(),
            _ => None,
        };
        asked
            .filter(|places| places.is_finite())
            .map_or(0, |places| (places.trunc() as i64).clamp(0, MOST_ENTRIES))
    }
}

impl Participant {
    pub fn name(&self) -> Option<&str> {
        let shown = self.profile.as_ref().map(|profile| &profile.display_name);
        first_name(&[shown.unwrap_or(&None), &self.username, &self.user_tag])
    }

    pub fn avatar(&self) -> Option<&str> {
        self.profile.as_ref()?.avatar_url.as_deref()
    }
}

impl Question {
    /// What its options say, in their order.
    pub fn options(&self) -> impl Iterator<Item = &str> {
        let options = self.options.as_array().into_iter().flatten();
        options.map(|option| option.as_str().unwrap_or_default())
    }

    /// Not asked yet.
    pub fn is_waiting(&self) -> bool {
        self.status == "DRAFT"
    }

    /// The one the players answer now.
    pub fn is_asked(&self) -> bool {
        self.status == "ONGOING"
    }

    pub fn is_over(&self) -> bool {
        self.status == "COMPLETED"
    }
}
