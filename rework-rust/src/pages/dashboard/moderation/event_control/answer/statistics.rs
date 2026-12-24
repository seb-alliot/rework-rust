//! The statistics and the registrations of an event.
use runique::prelude::{serde_json::Value, *};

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
