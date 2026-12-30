//! Tickets that count for the draw, bought or accepted by the staff: within the limits of
//! the lottery and of the member, while the lottery is held.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;
use sea_query::OnConflict;

use super::{Refusal, Stopped};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use entities_games::{
    lottery::{Column, Entity, Model},
    lottery_entry as entry,
};

/// The tickets of the member and of the lottery, once theirs count.
pub(crate) struct Counted {
    pub held: i32,
    pub total: i32,
}

/// Until when a lottery still takes tickets.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Until {
    /// The hour announced, for those who buy.
    ItsEnd,
    /// The draw, for what was asked in time: the staff may answer late.
    ItsDraw,
}

/// Holds the open lottery and adds `tickets` to those in play; gives it as it is then. The
/// purchases of a lottery go one after the other, and none slips in after the draw, which
/// holds it too.
pub(crate) async fn hold(
    transaction: &DatabaseTransaction,
    lottery_id: &str,
    tickets: i32,
    until: Until,
) -> Result<Model, Stopped> {
    let mut open = Entity::update_many()
        .col_expr(
            Column::TicketCount,
            runique::sea_orm::ExprTrait::add(Expr::col(Column::TicketCount), tickets),
        )
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(Column::Id.eq(lottery_id))
        .filter(Column::Status.eq("OPEN"));
    if until == Until::ItsEnd {
        open = open.filter(Column::EndsAt.gt(now()));
    }
    if open.exec(transaction).await?.rows_affected == 0 {
        return Err(Refusal::Closed.into());
    }
    let lottery = Entity::find_by_id(lottery_id).one(transaction).await?;
    Ok(lottery.ok_or(Refusal::Closed)?)
}

/// Refuses `more` tickets than the held lottery has left.
pub(crate) fn check_left(lottery: &Model, more: i32) -> Result<(), Refusal> {
    let total = i64::from(lottery.ticket_count) + i64::from(more);
    if lottery
        .max_tickets
        .is_some_and(|most| total > i64::from(most))
    {
        return Err(Refusal::SoldOut);
    }
    Ok(())
}

/// Refuses a member who would hold that many tickets. Zero sets no limit.
pub(crate) fn check_held(lottery: &Model, held: i32) -> Result<(), Refusal> {
    let most = lottery.max_tickets_per_member;
    if most > 0 && held > most {
        return Err(Refusal::Limit);
    }
    Ok(())
}

/// Adds the tickets to those of the member, within their limit. The lottery is held, and
/// already counts them.
pub(crate) async fn add_to_member(
    transaction: &DatabaseTransaction,
    lottery: &Model,
    user_id: &str,
    tickets: i32,
) -> Result<Counted, Stopped> {
    let row = entry::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        lottery_id: Set(lottery.id.clone()),
        guild_id: Set(lottery.guild_id.clone()),
        user_id: Set(user_id.to_string()),
        tickets: Set(tickets),
        created_at: Set(now()),
        updated_at: Set(now()),
    };
    let held = Expr::col((entry::Entity, entry::Column::Tickets));
    let held = entry::Entity::insert(row)
        .on_conflict(
            OnConflict::columns([entry::Column::LotteryId, entry::Column::UserId])
                .value(
                    entry::Column::Tickets,
                    runique::sea_orm::ExprTrait::add(held, tickets),
                )
                .update_column(entry::Column::UpdatedAt)
                .to_owned(),
        )
        .exec_with_returning(transaction)
        .await?
        .tickets;
    check_held(lottery, held)?;
    Ok(Counted {
        held,
        total: lottery.ticket_count,
    })
}

/// Tells the automations of the server that the member has more tickets. Once committed.
pub(crate) fn tell(lottery: &Model, user_id: &str, tickets: i32, counted: &Counted) {
    let event = BusinessEvent::LotteryTicketsBought {
        lottery_id: lottery.id.clone(),
        title: lottery.title.clone(),
        user_id: user_id.to_string(),
        tickets: tickets.into(),
        held: counted.held.into(),
        total: counted.total.into(),
    };
    announce(&lottery.guild_id, &event);
}
