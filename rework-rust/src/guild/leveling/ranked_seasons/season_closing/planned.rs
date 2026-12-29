//! Who gets what at the end of a season, and what they really got.
use runique::prelude::serde_json::{Value, from_value};
use runique::prelude::*;

use crate::ranked_seasons::{
    season_rewards::{self, Prize},
    season_standings::SeasonLine,
};

/// What a member is to get.
#[derive(Clone)]
pub(crate) struct Planned {
    pub user_id: String,
    pub rank: i64,
    pub role_id: Option<String>,
    pub coins: i64,
    pub is_taken_back: bool,
    /// The XP it is for; `None` for the reward of a rank.
    pub tier_xp: Option<i64>,
}

/// What each rank earned. The role of the first one is added to what the first rank gives.
pub(super) fn of_ranks(
    prizes: &[Prize],
    standings: &[SeasonLine],
    top_role: Option<&str>,
) -> Vec<Planned> {
    let at = |rank: i64| standings.iter().find(|line| line.rank == rank);
    let mut planned: Vec<Planned> = prizes
        .iter()
        .filter_map(|prize| {
            let line = at(prize.from)?;
            Some(Planned {
                user_id: line.user_id.clone(),
                rank: prize.from,
                role_id: prize.role_id.clone(),
                coins: prize.coins,
                is_taken_back: prize.is_taken_back,
                tier_xp: None,
            })
        })
        .collect();
    if let (Some(winner), Some(top_role)) = (at(1), top_role) {
        let has_it = |gift: &Planned| gift.rank == 1 && gift.role_id.as_deref() == Some(top_role);
        if !planned.iter().any(has_it) {
            planned.push(Planned {
                user_id: winner.user_id.clone(),
                rank: 1,
                role_id: Some(top_role.to_string()),
                coins: 0,
                is_taken_back: false,
                tier_xp: None,
            });
        }
    }
    planned
}

/// What each tier gives those who reached it, on top of the rest. `members` are those above
/// the lowest one, the first ones first.
pub(super) fn of_tiers(tiers: &[Prize], members: &[(String, i32)]) -> Vec<Planned> {
    let of_tier = |tier: &Prize| {
        let ranked = members.iter().zip(1_i64..);
        ranked
            .filter(|((_, xp), _)| i64::from(*xp) >= tier.from)
            .map(|((user_id, _), rank)| Planned {
                user_id: user_id.clone(),
                rank,
                role_id: tier.role_id.clone(),
                coins: tier.coins,
                is_taken_back: tier.is_taken_back,
                tier_xp: Some(tier.from),
            })
            .collect::<Vec<_>>()
    };
    tiers.iter().flat_map(of_tier).collect()
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum RoleStatus {
    Given,
    /// Discord would refuse: the place of the role, an integration, a missing right.
    Blocked,
    MemberLeft,
    Failed,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum CoinsStatus {
    Given,
    EconomyOff,
    Failed,
}

/// What a member really got, as the bot reads it again; a status is `None` when nothing of
/// the kind was planned.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Outcome {
    pub user_id: String,
    pub rank: i64,
    pub role_id: Option<String>,
    pub coins: i64,
    pub role_status: Option<RoleStatus>,
    pub coins_status: Option<CoinsStatus>,
    #[serde(default)]
    pub rotate: bool,
    // The bot leaves out an entry where it is `null`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tier_xp: Option<i64>,
}

impl Outcome {
    pub fn is_complete(&self) -> bool {
        self.role_status
            .is_none_or(|status| status == RoleStatus::Given)
            && self
                .coins_status
                .is_none_or(|status| status == CoinsStatus::Given)
    }

    /// What is still to be given: a part already given isn't given twice.
    pub fn missing(&self) -> Planned {
        let has_role = self.role_status == Some(RoleStatus::Given);
        let has_coins = self.coins_status == Some(CoinsStatus::Given);
        Planned {
            user_id: self.user_id.clone(),
            rank: self.rank,
            role_id: self.role_id.clone().filter(|_| !has_role),
            coins: if has_coins { 0 } else { self.coins },
            is_taken_back: self.rotate,
            tier_xp: self.tier_xp,
        }
    }
}

/// What the end of a season wrote down.
pub(super) fn outcomes(stored: Option<&Value>) -> Vec<Outcome> {
    let entries = season_rewards::given(stored).into_iter();
    entries.filter_map(|entry| from_value(entry).ok()).collect()
}
