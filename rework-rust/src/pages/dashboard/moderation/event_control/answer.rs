//! What the bot answers about an event that is running: the event with those
//! who play it, its statistics, its registrations and its tournament.
use runique::prelude::serde_json::Value;
use runique::prelude::*;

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
    options: Value,
    pub correct_option_index: Option<i64>,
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
    /// What its option `index` says; `None` when it says nothing.
    pub fn option(&self, index: i64) -> Option<&str> {
        let index = usize::try_from(index).ok()?;
        self.options
            .get(index)?
            .as_str()
            .filter(|label| !label.is_empty())
    }
}

/// `/events/{id}/stats`.
#[derive(Deserialize)]
pub struct StatsAnswer {
    pub stats: Option<Stats>,
}

/// Those of a quiz are about one question; those of a flag hunt list its
/// challenges.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub question_id: Option<String>,
    pub question_text: Option<String>,
    distribution: Option<HashMap<String, Value>>,
    #[serde(default)]
    pub latest_responses: Vec<Given>,
    #[serde(default)]
    pub responses: Vec<Given>,
    #[serde(default)]
    pub challenges: Vec<Solved>,
}

/// What a player answered.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Given {
    pub user_id: String,
    #[serde(default)]
    pub option_index: i64,
    pub option_label: Option<String>,
    #[serde(default)]
    pub is_correct: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Solved {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub points: i64,
    #[serde(default)]
    pub xp_reward: i64,
    #[serde(default)]
    pub solve_count: i64,
    #[serde(default)]
    pub solves: Vec<Solve>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Solve {
    #[serde(default)]
    pub username: String,
    pub solved_at: Option<DateTime<Utc>>,
}

impl Stats {
    /// How many chose each option, the first option first.
    pub fn chosen(&self) -> Vec<i64> {
        let Some(distribution) = &self.distribution else {
            return Vec::new();
        };
        let mut counts: Vec<(u32, i64)> = distribution
            .iter()
            .map(|(option, count)| {
                let count = count.as_f64().map_or(0, |count| count as i64);
                (option.parse().unwrap_or(u32::MAX), count)
            })
            .collect();
        counts.sort_by_key(|(option, _)| *option);
        counts.into_iter().map(|(_, count)| count).collect()
    }
}

/// `/events/{id}/registrations`.
#[derive(Deserialize)]
pub struct RegistrationsAnswer {
    #[serde(default)]
    pub registrations: Vec<Registration>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Registration {
    pub user_id: String,
    pub user_tag: Option<String>,
    pub username: Option<String>,
    pub avatar_url: Option<String>,
    pub seed: Option<i64>,
    pub team_name: Option<String>,
    pub team_members: Option<Vec<TeamMember>>,
    pub form_data: Option<Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct TeamMember {
    #[serde(default)]
    pub name: String,
}

/// `/events/{id}/tournament`.
#[derive(Deserialize)]
pub struct TournamentAnswer {
    pub tournament: Option<Tournament>,
}

#[derive(Deserialize)]
pub struct Tournament {
    pub event: TournamentEvent,
    #[serde(default)]
    pub registrations: i64,
    #[serde(default)]
    pub seeded: bool,
    pub settings: Settings,
    #[serde(default)]
    pub entrants: Vec<Entrant>,
    #[serde(default)]
    pub stages: Vec<Stage>,
    #[serde(default)]
    pub standings: Vec<Standing>,
    pub champion: Option<Entrant>,
}

#[derive(Deserialize)]
pub struct TournamentEvent {
    #[serde(default)]
    pub title: String,
    /// Shown on its public page.
    pub description: Option<String>,
    #[serde(default)]
    pub status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub best_of: i64,
    pub final_best_of: Option<i64>,
    #[serde(default)]
    pub set_detail: bool,
    #[serde(default)]
    pub team_size: i64,
    #[serde(default)]
    pub group_qualifiers: i64,
}

#[derive(Deserialize)]
pub struct Entrant {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub seed: i64,
    #[serde(default)]
    pub members: Vec<String>,
}

/// A group, or a tree of the tournament: `W`, `L`, `GF`, `P3`, `PO`, or `G0`
/// and the following for the groups.
#[derive(Deserialize)]
pub struct Stage {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub rounds: Vec<Vec<Match>>,
    #[serde(default)]
    pub table: Vec<GroupRow>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    #[serde(default)]
    pub stage: String,
    #[serde(default)]
    pub round: i64,
    #[serde(default)]
    pub position: i64,
    #[serde(default)]
    pub number: i64,
    #[serde(default)]
    pub best_of: i64,
    pub player1: Option<Entrant>,
    pub player2: Option<Entrant>,
    #[serde(default)]
    pub score1: i64,
    #[serde(default)]
    pub score2: i64,
    /// The score of each set, when the tournament asks for it.
    #[serde(default)]
    pub sets: Value,
    pub winner: Option<i64>,
    #[serde(default)]
    pub status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    pub entrant: Entrant,
    #[serde(default)]
    pub rank: i64,
    #[serde(default)]
    pub wins: i64,
    #[serde(default)]
    pub losses: i64,
    #[serde(default)]
    pub sets_won: i64,
    #[serde(default)]
    pub sets_lost: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub entrant: Entrant,
    pub placement: Option<i64>,
    #[serde(default)]
    pub wins: i64,
    #[serde(default)]
    pub losses: i64,
    #[serde(default)]
    pub sets_won: i64,
    #[serde(default)]
    pub sets_lost: i64,
}

impl Match {
    /// Its two players are known: its score can be given.
    pub fn is_ready(&self) -> bool {
        let has_both = self.player1.is_some() && self.player2.is_some();
        has_both && !matches!(self.status.as_str(), "waiting" | "bye")
    }

    pub fn is_played(&self) -> bool {
        matches!(self.status.as_str(), "done" | "live")
    }
}
