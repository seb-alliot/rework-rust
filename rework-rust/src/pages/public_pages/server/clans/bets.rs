//! What the members bet between them: the best bettors of the season and the
//! latest bets settled.
use runique::prelude::*;

use super::{
    ago, amount,
    answer::{Bet, Bettor, BettorRewards, Clans, Found, Side},
    signed,
};
use crate::pages::{
    dashboard::shared::translated_texts::{text, text_with},
    public_pages::server::{Face, safe_color},
};

const NAMES_SHOWN: usize = 3;

#[derive(Serialize)]
pub struct Bets {
    /// In place of the lists, when they are empty.
    nothing: Option<String>,
    rewards: Option<Rewards>,
    bettors: Vec<BettorRow>,
    bets: Vec<BetRow>,
}

#[derive(Serialize)]
struct Rewards {
    points: String,
    role: Option<String>,
    role_color: Option<String>,
}

#[derive(Serialize)]
struct BettorRow {
    place: usize,
    podium: Option<usize>,
    face: Face,
    wins: i64,
    losses: i64,
    streak: Option<String>,
    net: String,
    is_loss: bool,
    reward: Option<String>,
    takes_role: bool,
}

#[derive(Serialize)]
struct BetRow {
    subject: String,
    when: String,
    winners: String,
    /// The name of the side, for more than one winner.
    side: Option<String>,
    losers: String,
    gain: String,
    credit: Option<String>,
}

/// `Ana, Bo, Cy et 2 autre(s)`, or the only one with their clan.
fn names(side: &[Side]) -> String {
    let shown: Vec<_> = side
        .iter()
        .take(NAMES_SHOWN)
        .map(|one| one.display_name.as_str())
        .collect();
    let shown = shown.join(", ");
    match side {
        [] => "-".to_string(),
        [
            Side {
                clan_name: Some(clan),
                ..
            },
        ] => format!("{shown} ({clan})"),
        _ if side.len() > NAMES_SHOWN => {
            let others = (side.len() - NAMES_SHOWN).to_string();
            text_with(
                "clan_public_bets_and_others",
                &[("names", &shown), ("count", &others)],
            )
        }
        _ => shown,
    }
}

impl Rewards {
    fn of(rewards: &BettorRewards) -> Self {
        let role = rewards.role_name.as_deref().filter(|name| !name.is_empty());
        let color = rewards.role_color.as_deref().and_then(safe_color);
        Self {
            points: text_with(
                "clan_public_bettors_rewards",
                &[
                    ("top1", &amount(rewards.top1)),
                    ("top2", &amount(rewards.top2)),
                    ("top3", &amount(rewards.top3)),
                ],
            ),
            role: role.map(|name| {
                text_with(
                    "clan_public_bettors_rewards_role",
                    &[("role", &format!("@{name}"))],
                )
            }),
            role_color: color.map(str::to_string),
        }
    }
}

impl BettorRow {
    fn of(place: usize, bettor: &Bettor, is_searched: bool, gives_role: bool) -> Self {
        let streak =
            |count: i64| text_with("clan_public_bettors_streak", &[("n", &count.to_string())]);
        let reward = |reward: f64| {
            text_with(
                "clan_public_bettors_reward_amount",
                &[("amount", &amount(reward))],
            )
        };
        Self {
            place,
            podium: Some(place).filter(|place| *place <= 3 && !is_searched),
            face: bettor.person.face(),
            wins: bettor.wins,
            losses: bettor.losses,
            streak: (bettor.best_streak > 1).then(|| streak(bettor.best_streak)),
            net: signed(bettor.net_gain),
            is_loss: bettor.net_gain < 0.0,
            reward: (bettor.reward > 0.0).then(|| reward(bettor.reward)),
            takes_role: gives_role && bettor.podium_rank == Some(1),
        }
    }
}

impl BetRow {
    fn of(bet: &Bet) -> Self {
        let gain: f64 = bet.winners.iter().map(|winner| winner.net_gain).sum();
        let credit =
            |credit: f64| text_with("clan_public_bets_on_credit", &[("amount", &amount(credit))]);
        Self {
            subject: bet.subject.clone(),
            when: ago(&bet.resolved_at),
            winners: names(&bet.winners),
            side: bet
                .winning_side_label
                .clone()
                .filter(|label| !label.is_empty() && bet.winners.len() > 1),
            losers: names(&bet.losers),
            gain: format!("+{}", amount(gain)),
            credit: (bet.credit_used > 0.0).then(|| credit(bet.credit_used)),
        }
    }
}

impl Bets {
    pub fn of(answer: &Clans, found: Option<&Found>) -> Self {
        let (bettors, bets) = match found {
            Some(found) => (&found.bettors, &found.bets),
            None => (&answer.bettors, &answer.recent_bets),
        };
        let nothing = (bettors.is_empty() && bets.is_empty()).then(|| {
            text(if found.is_some() {
                "clan_public_search_no_match"
            } else {
                "clan_public_bets_empty"
            })
        });
        // What the search found says nothing of the podium of the season.
        let rewards = answer
            .bettor_rewards
            .as_ref()
            .filter(|_| found.is_none())
            .map(Rewards::of);
        let gives_role = rewards.as_ref().is_some_and(|given| given.role.is_some());
        Self {
            nothing,
            rewards,
            bettors: (1..)
                .zip(bettors)
                .map(|(place, bettor)| BettorRow::of(place, bettor, found.is_some(), gives_role))
                .collect(),
            bets: bets.iter().map(BetRow::of).collect(),
        }
    }
}
