//! The points a bet moves: taken as someone comes in, given back when it is called off,
//! paid to those who won. All of it in the transaction that changes the bet.
use runique::{prelude::*, sea_orm::DatabaseTransaction};

use super::rules::Funding;
use entities_games::{clan_bet as bet, clan_bet_participant as participant};
use guild_progression::clans::{
    contributions::{Credited, Line, Points, credit_in, relay, source, tell_credited, write_line},
    debts,
};

/// A movement written, to tell of once committed.
pub(super) struct Moved {
    clan_id: String,
    user_key: String,
    season: i32,
    amount: i64,
    /// The part of a stake taken on credit, and what the member owes since.
    credit: i64,
    owed: i64,
    credited: Credited,
}

impl Moved {
    fn line(&self) -> Line<'_> {
        Line {
            clan_id: &self.clan_id,
            user_id: &self.user_key,
            amount: self.amount,
            source: source::BET,
            season: self.season,
            credit: self.credit,
        }
    }

    pub fn tell(&self, db: &ADb, guild_id: &str) {
        let points = Points::new(&self.clan_id, &self.user_key, self.season, self.amount);
        tell_credited(db, guild_id, points, &self.credited);
        relay(db, guild_id, &self.line(), None);
        if self.credit > 0 {
            debts::tell_opened(guild_id, &self.user_key, self.credit, self.owed);
        }
    }
}

/// Takes a stake; gives what really left the score with it.
pub(super) async fn take(
    transaction: &DatabaseTransaction,
    bet: &bet::Model,
    clan_id: &str,
    user_key: &str,
    funding: Funding,
) -> Result<(Moved, i64), DbErr> {
    let data_id = bet.guild_id.as_str();
    let points = Points::new(clan_id, user_key, bet.season, -funding.points);
    let credited = credit_in(transaction, data_id, points).await?;
    let owed = if funding.credit > 0 {
        debts::open(transaction, data_id, user_key, funding.credit).await?
    } else {
        0
    };
    let moved = Moved {
        clan_id: clan_id.to_string(),
        user_key: user_key.to_string(),
        season: bet.season,
        amount: credited.granted,
        credit: funding.credit,
        owed,
        credited,
    };
    write_line(transaction, data_id, &moved.line()).await?;
    Ok((moved, -credited.granted))
}

/// Gives a member back their stake: the points return, the credit is wiped. The part
/// of it gains already repaid is given back in points.
pub(super) async fn give_back(
    transaction: &DatabaseTransaction,
    bet: &bet::Model,
    staked: &participant::Model,
) -> Result<Option<Moved>, DbErr> {
    let data_id = bet.guild_id.as_str();
    let user_key = staked.user_key.as_str();
    let mut amount = i64::from(Ord::max(0, staked.escrow));
    if staked.debt > 0 {
        let debt = i64::from(staked.debt);
        amount += debt - debts::cancel(transaction, data_id, user_key, debt).await?;
    }
    let Some(clan_id) = staked.clan_id.as_deref().filter(|_| amount > 0) else {
        if amount > 0 {
            let bet_id = &bet.id;
            tracing::warn!(
                user_key,
                bet_id,
                amount,
                "mise sans clan, points non rendus"
            );
        }
        return Ok(None);
    };
    // Not a gain: it repays no debt.
    let points = Points {
        skips_debt: true,
        ..Points::new(clan_id, user_key, bet.season, amount)
    };
    let credited = credit_in(transaction, data_id, points).await?;
    let returned = Moved {
        clan_id: clan_id.to_string(),
        user_key: user_key.to_string(),
        season: bet.season,
        amount: credited.granted,
        credit: 0,
        owed: 0,
        credited,
    };
    write_line(transaction, data_id, &returned.line()).await?;
    Ok(Some(returned))
}

/// Pays a winner in the clan they had as they came in; who owes repays first. Gives what
/// arrived with the part of it that repaid.
pub(super) async fn pay(
    transaction: &DatabaseTransaction,
    bet: &bet::Model,
    winner: &participant::Model,
    due: i64,
) -> Result<Option<(Moved, i64, i64)>, DbErr> {
    let Some(clan_id) = winner.clan_id.as_deref().filter(|_| due > 0) else {
        return Ok(None);
    };
    let data_id = bet.guild_id.as_str();
    let user_key = winner.user_key.as_str();
    let points = Points::new(clan_id, user_key, bet.season, due);
    let credited = credit_in(transaction, data_id, points).await?;
    let received = credited.granted + credited.debt_repaid;
    let paid = Moved {
        clan_id: clan_id.to_string(),
        user_key: user_key.to_string(),
        season: bet.season,
        amount: received,
        credit: 0,
        owed: 0,
        credited,
    };
    // The line holds the whole gain: what repaid the debt has its own, taken off.
    write_line(transaction, data_id, &paid.line()).await?;
    Ok(Some((paid, received, credited.debt_repaid)))
}
