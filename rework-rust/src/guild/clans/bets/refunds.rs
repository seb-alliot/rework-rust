//! The bets called off: each one gets back what they staked. All of them are as a season
//! ends, for a bet judged later would pay in a ranking that is closed.
use std::time::Duration;

use runique::sea_orm::{Condition, DatabaseTransaction, TransactionTrait};
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{JOINED, OPEN, refunded_message};
use base_bot::told::{
    business_events::{BusinessEvent, Refund, announce},
    live_updates::{self, tell_pages},
};
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Message},
    server_content::threads::{ThreadState, set_state},
};
use entities_games::{clan_bet as bet, clan_bet_participant as participant, clan_bet_side as side};
use guild_progression::clans::{
    contributions::{Line, Points, credit_in, relay, source, write_line},
    debts,
};

const REFUNDED: &str = "REFUNDED";
pub(super) const LOCKED: &str = "LOCKED";
/// A bet locked for longer was left so by a failure: nobody works on it.
const LONGEST_LOCK: Duration = Duration::from_secs(5 * 60);

/// A bet called off, with its sides and everyone on them.
pub(super) struct CalledOff {
    pub bet: bet::Model,
    pub sides: Vec<side::Model>,
    pub participants: Vec<participant::Model>,
}

/// Points that went back to a clan.
pub(super) struct Returned {
    clan_id: String,
    user_key: String,
    amount: i64,
    season: i32,
}

impl Returned {
    fn line(&self) -> Line<'_> {
        Line {
            clan_id: &self.clan_id,
            user_id: &self.user_key,
            amount: self.amount,
            source: source::BET,
            season: self.season,
            credit: 0,
        }
    }
}

/// The bets nobody settled, whatever their season: one left behind would outlive
/// every end to come. Not those someone is settling right now.
fn still_open() -> Condition {
    let abandoned = now() - LONGEST_LOCK;
    Condition::any()
        .add(bet::Column::Status.is_in(OPEN.into_iter().filter(|status| *status != LOCKED)))
        .add(
            Condition::all()
                .add(bet::Column::Status.eq(LOCKED))
                .add(bet::Column::UpdatedAt.lt(abandoned)),
        )
}

/// Gives a member back their stake: the points return, the credit is wiped. The part
/// of it gains already repaid is given back in points.
async fn give_back(
    transaction: &DatabaseTransaction,
    bet: &bet::Model,
    staked: &participant::Model,
) -> Result<Option<Returned>, DbErr> {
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
    let returned = Returned {
        clan_id: clan_id.to_string(),
        user_key: user_key.to_string(),
        amount: credited.granted,
        season: bet.season,
    };
    write_line(transaction, data_id, &returned.line()).await?;
    Ok(Some(returned))
}

/// Calls the bet off and gives everything back, or changes nothing. `None` when
/// it was settled meanwhile.
pub(super) async fn call_off(
    db: &ADb,
    bet_id: &str,
) -> Result<Option<(CalledOff, Vec<Returned>)>, DbErr> {
    let transaction = db.begin().await?;
    let bet = search!(bet::Entity => Id eq bet_id)
        .filter(still_open())
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(mut bet) = bet else {
        return Ok(None);
    };
    let (closed_at, status) = (now(), REFUNDED.to_string());
    bet::Entity::update_many()
        .set(bet::ActiveModel {
            status: Set(status.clone()),
            winning_side_id: Set(None),
            resolved_by_id: Set(None),
            resolved_at: Set(Some(closed_at)),
            updated_at: Set(closed_at),
            ..Default::default()
        })
        .filter(bet::Column::Id.eq(bet_id))
        .exec(&transaction)
        .await?;
    bet.status = status;
    let sides = search!(side::Entity => BetId eq bet_id, asc Position)
        .into_select()
        .all(&transaction)
        .await?;
    let participants = search!(participant::Entity => BetId eq bet_id, asc JoinedAt)
        .into_select()
        .all(&transaction)
        .await?;
    // Always in the same order: two bets given back at once never wait for
    // each other.
    let mut staked: Vec<&participant::Model> = participants
        .iter()
        .filter(|one| one.status == JOINED)
        .collect();
    staked.sort_by(|a, b| a.user_key.cmp(&b.user_key));
    let mut returned = Vec::new();
    for one in staked {
        returned.extend(give_back(&transaction, &bet, one).await?);
    }
    transaction.commit().await?;
    let called_off = CalledOff {
        bet,
        sides,
        participants,
    };
    Ok(Some((called_off, returned)))
}

fn engaged(one: &participant::Model) -> i64 {
    i64::from(Ord::max(0, one.escrow)) + i64::from(Ord::max(0, one.debt))
}

/// Tells the channel that follows the points, and those who listen.
pub(super) fn tell(db: &ADb, guild_id: &str, called_off: &CalledOff, returned: &[Returned]) {
    for one in returned {
        relay(db, guild_id, &one.line(), None);
    }
    let joined = called_off.participants.iter();
    let refunded: Vec<Refund> = joined
        .filter(|one| one.status == JOINED)
        .map(|one| Refund {
            user_id: one.user_id.clone(),
            amount: engaged(one),
        })
        .collect();
    if !refunded.is_empty() {
        let bet = &called_off.bet;
        let event = BusinessEvent::BetRefunded {
            bet_id: bet.id.clone(),
            subject: bet.subject.clone(),
            season: i64::from(bet.season),
            reason: REFUNDED.to_string(),
            refunded,
        };
        announce(guild_id, &event);
    }
}

/// Writes the outcome over the message of the bet, and closes its thread, which
/// `verdict` ends. A message that is gone doesn't hold anything back.
pub(super) async fn show(
    db: &ADb,
    called_off: &CalledOff,
    verdict: &str,
    lang: &Lang,
) -> Result<(), DbErr> {
    let bet = &called_off.bet;
    let bet_id = &bet.id;
    if let Some(message_id) = &bet.message_id {
        let message = refunded_message::written(db, called_off, lang).await?;
        if let Err(error) = messages::edit(&bet.channel_id, message_id, &message).await {
            tracing::warn!(%error, bet_id, "annonce du pari non rafraîchie");
        }
    }
    if let Some(thread_id) = &bet.thread_id {
        let verdict = lang.get(verdict).to_string();
        if let Err(error) = messages::post(thread_id, &Message::text(verdict)).await {
            tracing::warn!(%error, bet_id, "verdict non écrit dans le fil du pari");
        }
        let closed = ThreadState {
            is_locked: Some(true),
            is_archived: Some(true),
        };
        if let Err(error) = set_state(thread_id, closed, "").await {
            tracing::warn!(%error, bet_id, "fil du pari non fermé");
        }
    }
    Ok(())
}

/// Gives back the stakes of every open bet of the server, before the points of
/// the season are counted. One that fails stays as it was: the bot calls off the
/// bets of a season that is over. Their messages follow with [`Refunded::show`].
pub async fn refund_open_bets(db: &ADb, guild_id: &str, data_id: &str) -> Result<Refunded, DbErr> {
    let open: Vec<String> = search!(bet::Entity => GuildId eq data_id, asc Id)
        .filter(still_open())
        .into_select()
        .select_only()
        .column(bet::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    let mut refunded = Vec::new();
    for bet_id in open {
        match call_off(db, &bet_id).await {
            Ok(Some((called_off, returned))) => {
                tell(db, guild_id, &called_off, &returned);
                refunded.push(called_off);
            }
            Ok(None) => {}
            Err(error) => tracing::error!(%error, guild_id, bet_id, "pari ouvert non remboursé"),
        }
    }
    if !refunded.is_empty() {
        let count = refunded.len();
        tracing::info!(guild_id, count, "paris remboursés à la fin de la saison");
        tell_pages(guild_id, live_updates::CLAN_BETS);
    }
    Ok(Refunded(refunded))
}

/// The bets just called off.
pub struct Refunded(Vec<CalledOff>);

impl Refunded {
    /// Shows it on Discord.
    pub async fn show(&self, db: &ADb, lang: &Lang) {
        for called_off in &self.0 {
            if let Err(error) = show(db, called_off, "bot.y4_clanBet_thread_season_end", lang).await
            {
                let bet_id = &called_off.bet.id;
                tracing::warn!(%error, bet_id, "pari remboursé non annoncé");
            }
        }
    }
}
