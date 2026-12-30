//! Writing a vote, once what the giver already gave allows it.
use runique::prelude::*;
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use sea_query::{Func, Query};

use super::{Refusal, Thanks};
use crate::{
    kept_settings::KeptSettings,
    standings::{points_of, today, votes_on},
};
use base_database::data_server::data_server;
use entities_progression::reputation_vote::{ActiveModel, Column, Entity, ReputationVoteKind};

pub(super) struct Written {
    pub id: String,
    /// The points of the receiver without this vote, then with it.
    pub before: i64,
    pub after: i64,
}

/// Two locks, always in this order. The giver's is the one of the TypeScript bot: two
/// thanks at once can't go past the limit of the day. The receiver's makes the points
/// exact: of two members thanking the same one at once, the second counts the first, so
/// only one of them sees a tier reached.
///
/// Who waits for a receiver holds a giver, and who holds a receiver waits for nobody:
/// two members thanking each other never block one another.
pub(super) async fn write(
    db: &ADb,
    guild_id: &str,
    thanks: &Thanks,
    settings: &KeptSettings,
) -> Result<Result<Written, Refusal>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let day = today(db, guild_id).await?;

    let transaction = db.begin().await?;
    lock_giver(&transaction, guild_id, &thanks.giver_id).await?;
    let refusal = refusal(&transaction, &data_id, &day, thanks, settings).await?;
    if let Some(refusal) = refusal {
        return Ok(Err(refusal));
    }
    lock_receiver(&transaction, &data_id, &thanks.receiver_id).await?;
    let vote = ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.clone()),
        giver_id: Set(thanks.giver_id.clone()),
        receiver_id: Set(thanks.receiver_id.clone()),
        kind: Set(ReputationVoteKind::Vote),
        value: Set(1),
        reason: Set(thanks.reason.clone()),
        day: Set(Some(day)),
        channel_id: Set(thanks.channel_id.clone()),
        message_id: Set(thanks.message_id.clone()),
        reaction_emoji: Set(thanks.reaction_emoji.clone()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    let after = points_of(&transaction, &data_id, &thanks.receiver_id).await?;
    transaction.commit().await?;
    Ok(Ok(Written {
        id: vote.id,
        before: after - i64::from(vote.value),
        after,
    }))
}

async fn refusal(
    transaction: &DatabaseTransaction,
    data_id: &str,
    day: &str,
    thanks: &Thanks,
    settings: &KeptSettings,
) -> Result<Option<Refusal>, DbErr> {
    let giver = thanks.giver_id.as_str();
    let limit = settings.daily_limit;
    if votes_on(transaction, data_id, giver, day).await? >= i64::from(limit) {
        return Ok(Some(Refusal::DailyLimit(limit)));
    }

    let days = settings.same_member_cooldown_days;
    if days > 0 {
        let last: Option<Option<String>> = search!(
            Entity =>
            GuildId eq data_id,
            GiverId eq giver,
            ReceiverId eq thanks.receiver_id.as_str(),
            Kind eq ReputationVoteKind::Vote,
            desc CreatedAt
        )
        .into_select()
        .select_only()
        .column(Column::Day)
        .into_tuple()
        .one(transaction)
        .await?;
        let elapsed = last.flatten().and_then(|last| days_between(&last, day));
        if elapsed.is_some_and(|elapsed| elapsed < i64::from(days)) {
            return Ok(Some(match days {
                1 => Refusal::AlreadyToday,
                days => Refusal::Cooldown(days),
            }));
        }
    }

    // The same reaction, taken off then put back, doesn't thank twice.
    if let (Some(emoji), Some(message_id)) = (&thanks.reaction_emoji, &thanks.message_id) {
        let same = search!(
            Entity =>
            GuildId eq data_id,
            GiverId eq giver,
            MessageId eq message_id.as_str(),
            ReactionEmoji eq emoji.as_str()
        )
        .into_select()
        .count(transaction)
        .await?;
        if same > 0 {
            return Ok(Some(Refusal::AlreadyToday));
        }
    }
    Ok(None)
}

/// From a day to another, written `2026-12-30`.
fn days_between(from: &str, to: &str) -> Option<i64> {
    let read = |day: &str| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok();
    Some((read(to)? - read(from)?).num_days())
}

/// The lock `giveRep` takes, by the server the vote is given on and not by the main one of
/// its network: until the end of the transaction, whichever bot writes.
async fn lock_giver(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    giver_id: &str,
) -> Result<(), DbErr> {
    let name = format!("reputation:{guild_id}:{giver_id}");
    let lock = Func::cust("pg_advisory_xact_lock").arg(number_of(name));
    transaction
        .execute(&Query::select().expr(lock).to_owned())
        .await?;
    Ok(())
}

/// Named by two numbers: PostgreSQL never mistakes such a lock for one named by a single
/// number, as the giver's is.
pub(crate) async fn lock_receiver(
    transaction: &DatabaseTransaction,
    data_id: &str,
    receiver_id: &str,
) -> Result<(), DbErr> {
    let lock = Func::cust("pg_advisory_xact_lock")
        .arg(number_of("reputation-received".to_string()))
        .arg(number_of(format!("{data_id}:{receiver_id}")));
    transaction
        .execute(&Query::select().expr(lock).to_owned())
        .await?;
    Ok(())
}

fn number_of(name: String) -> sea_query::FunctionCall {
    Func::cust("hashtext").arg(name)
}
