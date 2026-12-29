//! The settled bets of the season, and the ranking of who bets.
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    answers::{BetMember, Bettor, ShownBet},
    people::{Clans, People},
};
use crate::bets::{
    JOINED,
    standings::{self, Outcome, Standing},
};
use base_writing::format::iso_date;
use entities_games::{clan_bet as bet, clan_bet_participant as participant, clan_bet_side as side};
use guild_progression::clans::main_accounts;

pub const SETTLED: &str = "RESOLVED";

/// A settled bet with who took part in it.
pub struct SettledBet {
    pub bet: bet::Model,
    pub members: Vec<participant::Model>,
    winning_side: Option<String>,
}

impl SettledBet {
    fn has_won(&self, member: &participant::Model) -> bool {
        self.bet.winning_side_id.as_ref() == Some(&member.side_id)
    }

    fn settled_at(&self) -> NaiveDateTime {
        self.bet.resolved_at.unwrap_or(self.bet.updated_at)
    }

    pub fn user_ids(&self) -> impl Iterator<Item = &str> {
        self.members.iter().map(|member| member.user_id.as_str())
    }
}

fn engaged(member: &participant::Model) -> i64 {
    i64::from(member.escrow) + i64::from(member.debt)
}

/// `bets` with their sides and who joined them, in the same order.
pub async fn with_members(db: &ADb, bets: Vec<bet::Model>) -> Result<Vec<SettledBet>, DbErr> {
    let ids: Vec<&str> = bets.iter().map(|bet| bet.id.as_str()).collect();
    let winning: Vec<&str> = bets
        .iter()
        .filter_map(|bet| bet.winning_side_id.as_deref())
        .collect();
    let (labels, members) = tokio::try_join!(
        search!(side::Entity => Id in (winning))
            .into_select()
            .select_only()
            .columns([side::Column::Id, side::Column::Label])
            .into_tuple::<(String, String)>()
            .all(db),
        search!(participant::Entity => BetId in (ids), Status eq JOINED, asc JoinedAt).all(db),
    )?;
    let labels: HashMap<String, String> = labels.into_iter().collect();
    let mut of_bets: HashMap<String, Vec<participant::Model>> = HashMap::new();
    for member in members {
        of_bets
            .entry(member.bet_id.clone())
            .or_default()
            .push(member);
    }
    let settled = bets.into_iter().map(|bet| SettledBet {
        members: of_bets.remove(&bet.id).unwrap_or_default(),
        winning_side: bet
            .winning_side_id
            .as_ref()
            .and_then(|id| labels.get(id).cloned()),
        bet,
    });
    Ok(settled.collect())
}

/// The ranking over `bets`, the accounts of a member counted as one.
pub async fn ranking<'a>(
    db: &ADb,
    data_id: &str,
    bets: impl IntoIterator<Item = &'a SettledBet>,
) -> Result<Vec<Standing>, DbErr> {
    let mut decided: Vec<&SettledBet> = bets
        .into_iter()
        .filter(|settled| settled.bet.winning_side_id.is_some())
        .collect();
    decided.sort_by_key(|settled| settled.settled_at());
    let user_ids: HashSet<&str> = decided.iter().flat_map(|bet| bet.user_ids()).collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let mains = main_accounts(db, data_id, &user_ids).await?;
    let outcomes = decided.iter().map(|settled| {
        let members = settled.members.iter().map(|member| Outcome {
            user_id: mains
                .get(&member.user_id)
                .unwrap_or(&member.user_id)
                .clone(),
            engaged: engaged(member),
            payout: i64::from(member.payout),
            won: settled.has_won(member),
        });
        members.collect()
    });
    let outcomes: Vec<Vec<Outcome>> = outcomes.collect();
    Ok(standings::of_bets(&outcomes))
}

pub fn shown(settled: &SettledBet, clans: &Clans, people: &People) -> ShownBet {
    let shown = |won: bool| {
        let members = settled.members.iter();
        let members = members.filter(move |member| settled.has_won(member) == won);
        let members = members.map(|member| BetMember {
            user_id: member.user_id.clone(),
            face: people.face(&member.user_id),
            clan_name: member.clan_id.as_deref().and_then(|id| clans.name_of(id)),
            net_gain: if won {
                i64::from(member.payout) - engaged(member)
            } else {
                -engaged(member)
            },
        });
        members.collect()
    };
    let bet = &settled.bet;
    ShownBet {
        id: bet.id.clone(),
        subject: bet.subject.clone(),
        stake: bet.stake,
        shape: bet.shape.clone(),
        access: bet.access.clone(),
        pot: settled.members.iter().map(engaged).sum(),
        credit_used: settled
            .members
            .iter()
            .map(|member| i64::from(member.debt))
            .sum(),
        winning_side_label: settled.winning_side.clone(),
        winners: shown(true),
        losers: shown(false),
        resolved_at: iso_date(&settled.settled_at()),
    }
}

/// A line of the ranking; `place` is the step of the podium and what it earns.
pub fn bettor(standing: Standing, people: &People, place: Option<(usize, i64)>) -> Bettor {
    Bettor {
        face: people.face(&standing.user_id),
        podium_rank: place.map(|(rank, _)| rank),
        reward: place.map_or(0, |(_, reward)| reward),
        standing,
    }
}
