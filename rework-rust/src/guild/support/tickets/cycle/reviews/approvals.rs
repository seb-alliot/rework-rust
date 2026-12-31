//! What is written of a request while the staff decides: who accepted it, who deals with it.
use runique::{
    prelude::*,
    sea_orm::{QuerySelect, TransactionTrait},
    translation::Lang,
};

use crate::cycle::{Actor, NotDone, said};
use base_database::db::now;
use entities_support::ticket::{ActiveModel, Column, Entity, Model, TicketStatus};

/// Adds the approval of `reviewer` to the request; two people at once count for two.
pub(in crate::cycle) async fn approved_by(
    engine: &AEngine,
    ticket: &Model,
    reviewer: &Actor<'_>,
    lang: &Lang,
) -> Result<Model, NotDone> {
    let transaction = engine.db.begin().await?;
    let known = Entity::find_by_id(ticket.id.as_str())
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(known) = known.filter(|ticket| ticket.status == TicketStatus::Pending) else {
        return Err(NotDone::Refused(said(lang, "y3_ticket_already_handled")));
    };
    let mut approved_by = known.approved_by.clone().unwrap_or_default();
    if approved_by.iter().any(|id| id == reviewer.id) {
        let why = said(lang, "tka_review_already_approved");
        return Err(NotDone::Refused(why));
    }
    approved_by.push(reviewer.id.to_string());
    let mut counted: ActiveModel = known.into();
    counted.approved_by = Set(Some(approved_by));
    let ticket = counted.update(&transaction).await?;
    transaction.commit().await?;
    Ok(ticket)
}

/// Changes a request nobody has dealt with yet; whether it was one.
pub(in crate::cycle) async fn change_pending(
    engine: &AEngine,
    ticket_id: &str,
    mut change: ActiveModel,
) -> Result<bool, DbErr> {
    change.updated_at = Set(now());
    let changed = Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(ticket_id))
        .filter(Column::Status.eq(TicketStatus::Pending))
        .filter(Column::ReviewedAt.is_null())
        .exec(&engine.db)
        .await?;
    Ok(changed.rows_affected == 1)
}

/// The ticket couldn't open: someone else may deal with the request, and `reviewer_id` may
/// accept it again.
// Bot: `approvePendingTicket` kept their approval, and then refused them the second try: with
// as many reviewers as approvals needed, nobody could open the ticket any more.
pub(in crate::cycle) async fn release(engine: &AEngine, ticket_id: &str, reviewer_id: &str) {
    if let Err(error) = give_back(engine, ticket_id, reviewer_id).await {
        tracing::error!(%error, ticket_id, "demande de ticket non rendue au staff");
    }
}

async fn give_back(engine: &AEngine, ticket_id: &str, reviewer_id: &str) -> Result<(), DbErr> {
    let transaction = engine.db.begin().await?;
    let known = Entity::find_by_id(ticket_id)
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(known) = known.filter(|ticket| ticket.status == TicketStatus::Pending) else {
        return Ok(());
    };
    let approved_by = known.approved_by.clone().map(|mut approved_by| {
        approved_by.retain(|id| id != reviewer_id);
        approved_by
    });
    let mut free: ActiveModel = known.into();
    free.approved_by = Set(approved_by);
    free.reviewed_by_id = Set(None);
    free.reviewed_by_name = Set(None);
    free.reviewed_at = Set(None);
    free.update(&transaction).await?;
    transaction.commit().await
}
