//! What a season gives when it ends: to the first ones, and to whoever earned
//! enough XP.
use std::collections::BTreeMap;

use runique::prelude::*;

use super::answer::{Season, Status};
use pages_core::dashboard::shared::{
    people::assignable_roles::AssignableRoles,
    writing::translated_texts::{number, text, text_with},
};

const GIVEN: &str = "given";

/// A reward, for a [`Rank`] or a [`Tier`].
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prize<For> {
    #[serde(flatten)]
    pub target: For,
    pub role_id: Option<String>,
    pub coins: i64,
    /// The role is taken back when the next season ends.
    #[serde(default)]
    pub rotate: bool,
}

#[derive(Deserialize)]
pub struct Rank {
    pub rank: i64,
}

/// Whoever earned this much XP.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tier {
    pub min_xp: i64,
}

/// What became of a reward once the season ended.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    rank: i64,
    role_id: Option<String>,
    coins: i64,
    role_status: Option<String>,
    coins_status: Option<String>,
    /// For a reward given by XP.
    tier_xp: Option<i64>,
}

/// As `components/seasons/prizes.html` takes it.
#[derive(Serialize)]
pub struct Prizes {
    chips: Vec<Chip>,
    /// How many weren't given, when some weren't.
    pending: Option<String>,
}

#[derive(Serialize)]
struct Chip {
    tone: &'static str,
    icon: &'static str,
    /// Who it is for.
    target: String,
    reward: String,
    title: String,
    is_taken_back: bool,
}

impl Prizes {
    pub fn of(season: &Season, roles: &AssignableRoles) -> Self {
        if season.status == Status::Ended && !season.granted().is_empty() {
            Self::given(season.granted(), roles)
        } else {
            Self::planned(season, roles)
        }
    }

    fn planned(season: &Season, roles: &AssignableRoles) -> Self {
        let first = season.top_role_id.iter().map(|id| Chip {
            tone: "warning",
            icon: "crown",
            target: String::new(),
            reward: text_with("sea_top_role_chip", &[("role", roles.name(id))]),
            title: String::new(),
            is_taken_back: false,
        });
        let ranks = season.rewards().iter().map(|prize| Chip {
            tone: "neutral",
            icon: "",
            target: format!("#{}", prize.target.rank),
            reward: reward(prize.role_id.as_deref(), prize.coins, roles),
            title: String::new(),
            is_taken_back: prize.rotate,
        });
        let tiers = season.tiers().iter().map(|prize| Chip {
            tone: "primary",
            icon: "zap",
            target: from_xp(prize.target.min_xp),
            reward: reward(prize.role_id.as_deref(), prize.coins, roles),
            title: String::new(),
            is_taken_back: prize.rotate,
        });
        Self {
            chips: first.chain(ranks).chain(tiers).collect(),
            pending: None,
        }
    }

    fn given(outcomes: &[Outcome], roles: &AssignableRoles) -> Self {
        let mut chips = Vec::new();
        // One for each amount of XP, not for each member who reached it.
        let mut tiers: BTreeMap<i64, Vec<&Outcome>> = BTreeMap::new();
        for outcome in outcomes {
            match outcome.tier_xp {
                Some(xp) => tiers.entry(xp).or_default().push(outcome),
                None => chips.push(Chip::given(
                    format!("#{}", outcome.rank),
                    outcome.reward(roles),
                    &[outcome],
                )),
            }
        }
        for (xp, reached) in &tiers {
            let count = reached.len().to_string();
            let members = text_with("sea_tier_members", &[("count", &count)]);
            let reward = format!("{} · {members}", reached[0].reward(roles));
            chips.push(Chip::given(from_xp(*xp), reward, reached));
        }
        let pending = outcomes
            .iter()
            .filter(|outcome| !outcome.is_complete())
            .count();
        Self {
            chips,
            pending: (pending > 0)
                .then(|| text_with("sea_outcomes_pending", &[("count", &pending.to_string())])),
        }
    }
}

impl Chip {
    fn given(target: String, reward: String, outcomes: &[&Outcome]) -> Self {
        let mut problems: Vec<String> = Vec::new();
        for problem in outcomes.iter().flat_map(|outcome| outcome.problems()) {
            if !problems.contains(&problem) {
                problems.push(problem);
            }
        }
        let is_complete = problems.is_empty();
        Self {
            tone: if is_complete { "success" } else { "warning" },
            icon: if is_complete {
                "check"
            } else {
                "alert-triangle"
            },
            target,
            reward,
            title: if is_complete {
                text("sea_outcome_given")
            } else {
                problems.join(" · ")
            },
            is_taken_back: false,
        }
    }
}

impl Outcome {
    fn reward(&self, roles: &AssignableRoles) -> String {
        reward(self.role_id.as_deref(), self.coins, roles)
    }

    fn missing(&self) -> impl Iterator<Item = &str> {
        [&self.role_status, &self.coins_status]
            .into_iter()
            .filter_map(|status| status.as_deref())
            .filter(|status| *status != GIVEN)
    }

    fn is_complete(&self) -> bool {
        self.missing().next().is_none()
    }

    fn problems(&self) -> impl Iterator<Item = String> {
        self.missing().map(|status| {
            text(match status {
                "blocked" => "sea_outcome_blocked",
                "member_left" => "sea_outcome_member_left",
                "economy_off" => "sea_outcome_economy_off",
                _ => "sea_outcome_failed",
            })
        })
    }
}

fn from_xp(xp: i64) -> String {
    text_with("sea_tier_chip", &[("xp", &number(xp))])
}

/// `@Champion + 500 coins`.
fn reward(role_id: Option<&str>, coins: i64, roles: &AssignableRoles) -> String {
    let role = role_id.map(|id| format!("@{}", roles.name(id)));
    let coins =
        (coins > 0).then(|| text_with("sea_reward_coins_value", &[("coins", &number(coins))]));
    [role, coins]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" + ")
}
