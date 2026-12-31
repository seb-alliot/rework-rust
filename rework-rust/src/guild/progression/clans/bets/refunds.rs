//! The bets called off: each one gets back what they staked. All of them are as a season
//! ends, for a bet judged later would pay in a ranking that is closed.
use std::time::Duration;

use runique::{
    prelude::*,
    sea_orm::{Condition, DatabaseTransaction, TransactionTrait},
};

use super::{
    ACTIVE, JOINED, LOCKED, PENDING, REFUNDED,
    moved_points::{self, Moved},
    shown,
    whole_bet::{WholeBet, engaged},
};
use base_bot::told::{
    business_events::{BusinessEvent, Refund, announce},
    live_updates::{self, tell_pages},
};
use base_database::db::now;
use entities_games::clan_bet as bet;

/// A bet locked for longer was left so by a failure: nobody works on it.
const LONGEST_LOCK: Duration = Duration::from_secs(5 * 60);

/// How a bet ends without a winner, and who ended it; nobody for a season that ends.
#[derive(Clone, Copy)]
pub(super) struct Closing<'a> {
    pub status: &'static str,
    pub by: Option<&'a str>,
}

impl Closing<'_> {
    pub const BY_ITSELF: Self = Self {
        status: REFUNDED,
        by: None,
    };
}

/// The locks a failure left behind.
pub(super) fn abandoned() -> Condition {
    Condition::all()
        .add(bet::Column::Status.eq(LOCKED))
        .add(bet::Column::UpdatedAt.lt(now() - LONGEST_LOCK))
}

/// Whether nobody settled it, nor is doing so right now.
pub(super) fn is_open(bet: &bet::Model) -> bool {
    match bet.status.as_str() {
        PENDING | ACTIVE => true,
        LOCKED => bet.updated_at < now() - LONGEST_LOCK,
        _ => false,
    }
}

/// Gives everything back and writes how the bet ended, in the transaction that holds it.
/// [`tell`] follows, once committed.
pub(super) async fn give_all_back(
    transaction: &DatabaseTransaction,
    whole: &mut WholeBet,
    closing: Closing<'_>,
) -> Result<Vec<Moved>, DbErr> {
    let closed_at = now();
    let bet = &mut whole.bet;
    bet.status = closing.status.to_string();
    bet.winning_side_id = None;
    bet.resolved_by_id = closing.by.map(str::to_string);
    bet.resolved_at = Some(closed_at);
    bet.updated_at = closed_at;
    bet::Entity::update_many()
        .set(bet::ActiveModel {
            status: Set(bet.status.clone()),
            winning_side_id: Set(None),
            resolved_by_id: Set(bet.resolved_by_id.clone()),
            resolved_at: Set(bet.resolved_at),
            updated_at: Set(closed_at),
            ..Default::default()
        })
        .filter(bet::Column::Id.eq(bet.id.as_str()))
        .exec(transaction)
        .await?;
    give_stakes_back(transaction, whole).await
}

/// The stakes alone, for a bet about to be removed.
pub(super) async fn give_stakes_back(
    transaction: &DatabaseTransaction,
    whole: &WholeBet,
) -> Result<Vec<Moved>, DbErr> {
    // Always in the same order: two bets given back at once never wait for
    // each other.
    let mut staked = whole.joined();
    staked.sort_by(|a, b| a.user_key.cmp(&b.user_key));
    let mut returned = Vec::new();
    for one in staked {
        returned.extend(moved_points::give_back(transaction, &whole.bet, one).await?);
    }
    Ok(returned)
}

/// Tells the channel that follows the points, those who listen, and the pages open.
pub(super) fn tell(db: &ADb, whole: &WholeBet, returned: &[Moved]) {
    let guild_id = whole.guild_id.as_str();
    for one in returned {
        one.tell(db, guild_id);
    }
    tell_pages(guild_id, live_updates::CLAN_BETS);
    let joined = whole.participants.iter();
    let refunded: Vec<Refund> = joined
        .filter(|one| one.status == JOINED)
        .map(|one| Refund {
            user_id: one.user_id.clone(),
            amount: engaged(one),
        })
        .collect();
    if refunded.is_empty() {
        return;
    }
    let bet = &whole.bet;
    let event = BusinessEvent::BetRefunded {
        bet_id: bet.id.clone(),
        subject: bet.subject.clone(),
        season: i64::from(bet.season),
        reason: bet.status.clone(),
        refunded,
    };
    announce(guild_id, &event);
}

/// Calls the bet off and gives everything back, or changes nothing. `None` when
/// it was settled meanwhile.
pub(super) async fn call_off(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    bet_id: &str,
    closing: Closing<'_>,
) -> Result<Option<WholeBet>, DbErr> {
    let transaction = db.begin().await?;
    let held = WholeBet::held(&transaction, guild_id, data_id, bet_id).await?;
    let Some(mut whole) = held.filter(|whole| is_open(&whole.bet)) else {
        return Ok(None);
    };
    let returned = give_all_back(&transaction, &mut whole, closing).await?;
    transaction.commit().await?;
    tell(db, &whole, &returned);
    Ok(Some(whole))
}

/// Gives back the stakes of every open bet of the server, whatever their season, before
/// the points of the one that ends are counted: one left behind would outlive every end to
/// come. One that fails stays as it was: the bot calls off the bets of a season that is
/// over. Their messages follow with [`Refunded::show`].
pub async fn refund_open_bets(db: &ADb, guild_id: &str, data_id: &str) -> Result<Refunded, DbErr> {
    let still_open = Condition::any()
        .add(bet::Column::Status.is_in([PENDING, ACTIVE]))
        .add(abandoned());
    let open: Vec<String> = search!(bet::Entity => GuildId eq data_id, asc Id)
        .filter(still_open)
        .into_select()
        .select_only()
        .column(bet::Column::Id)
        .into_tuple()
        .all(db)
        .await?;
    let mut refunded = Vec::new();
    for bet_id in open {
        match call_off(db, guild_id, data_id, &bet_id, Closing::BY_ITSELF).await {
            Ok(called_off) => refunded.extend(called_off),
            Err(error) => tracing::error!(%error, guild_id, bet_id, "pari ouvert non remboursé"),
        }
    }
    if !refunded.is_empty() {
        let count = refunded.len();
        tracing::info!(guild_id, count, "paris remboursés à la fin de la saison");
    }
    Ok(Refunded(refunded))
}

/// The bets just called off.
pub struct Refunded(Vec<WholeBet>);

impl Refunded {
    /// Shows it on Discord.
    pub async fn show(&self, db: &ADb) {
        for whole in &self.0 {
            shown::show_closed(db, whole, "thread_season_end").await;
        }
    }
}
