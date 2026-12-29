//! `POST /lotteries/{lottery_id}/requests/{request_id}/{decision}`: tickets paid outside
//! Discord, which count once the staff accepts them.
mod notices;

use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};
use sea_query::OnConflict;

use super::{
    announcement, conflict,
    drafts::{find_lottery, record_write},
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_web::response::Failure;
use entities_games::{
    lottery::{self, Model},
    lottery_entry as entry,
    lottery_purchase::{self as purchase, ActiveModel, Column, Entity},
};
use guild_core::{access::Own, provisioning::to_the_end};

pub(super) use notices::expire_notices_aside;

#[derive(Deserialize)]
pub struct RequestInPath {
    lottery_id: String,
    request_id: String,
    /// `accept` or `reject`.
    decision: String,
}

/// The tickets of the member and of the lottery, once theirs count.
struct Counted {
    held: i64,
    total: i64,
}

/// Closes the requests left without an answer: nobody decided on them.
pub(super) async fn close_pending(
    transaction: &DatabaseTransaction,
    lottery_id: &str,
) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            status: Set("REJECTED".to_string()),
            decided_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(Column::LotteryId.eq(lottery_id))
        .filter(Column::Status.eq("PENDING"))
        .exec(transaction)
        .await?;
    Ok(())
}

/// Moves the request from waiting to `status`, once.
async fn mark<C: ConnectionTrait>(
    db: &C,
    request_id: &str,
    status: &str,
    staff_id: &str,
) -> Result<(), Failure> {
    let decided = Entity::update_many()
        .set(ActiveModel {
            status: Set(status.to_string()),
            decided_at: Set(Some(now())),
            decided_by: Set(Some(staff_id.to_string())),
            ..Default::default()
        })
        .filter(Column::Id.eq(request_id))
        .filter(Column::Status.eq("PENDING"))
        .exec(db)
        .await?;
    if decided.rows_affected == 0 {
        return Err(conflict("lot_request_not_pending"));
    }
    Ok(())
}

/// Counts the tickets of the request, within the limits of the lottery and of the member.
/// The lottery is held meanwhile, as for a purchase.
async fn accept(db: &ADb, request: &purchase::Model, staff_id: &str) -> Result<Counted, Failure> {
    let transaction = db.begin().await?;
    let lottery_id = request.lottery_id.as_str();
    let open = lottery::Entity::update_many()
        .col_expr(
            lottery::Column::TicketCount,
            runique::sea_orm::ExprTrait::add(
                Expr::col(lottery::Column::TicketCount),
                request.tickets,
            ),
        )
        .col_expr(lottery::Column::UpdatedAt, Expr::value(now()))
        .filter(lottery::Column::Id.eq(lottery_id))
        .filter(lottery::Column::Status.eq("OPEN"))
        .exec(&transaction)
        .await?;
    let limits: Option<(i32, Option<i32>, i32)> = lottery::Entity::find_by_id(lottery_id)
        .select_only()
        .columns([
            lottery::Column::TicketCount,
            lottery::Column::MaxTickets,
            lottery::Column::MaxTicketsPerMember,
        ])
        .into_tuple()
        .one(&transaction)
        .await?;
    let limits = limits.filter(|_| open.rows_affected > 0);
    let (total, most, most_each) = limits.ok_or_else(|| conflict("lot_not_open"))?;
    if most.is_some_and(|most| total > most) {
        return Err(conflict("lot_request_sold_out"));
    }
    mark(&transaction, &request.id, "PAID", staff_id).await?;

    let row = entry::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        lottery_id: Set(request.lottery_id.clone()),
        guild_id: Set(request.guild_id.clone()),
        user_id: Set(request.user_id.clone()),
        tickets: Set(request.tickets),
        created_at: Set(now()),
        updated_at: Set(now()),
    };
    let held = Expr::col((entry::Entity, entry::Column::Tickets));
    let held = entry::Entity::insert(row)
        .on_conflict(
            OnConflict::columns([entry::Column::LotteryId, entry::Column::UserId])
                .value(
                    entry::Column::Tickets,
                    runique::sea_orm::ExprTrait::add(held, request.tickets),
                )
                .update_column(entry::Column::UpdatedAt)
                .to_owned(),
        )
        .exec_with_returning(&transaction)
        .await?
        .tickets;
    // Zero sets no limit.
    if most_each > 0 && held > most_each {
        return Err(conflict("lot_request_limit"));
    }
    transaction.commit().await?;
    Ok(Counted {
        held: held.into(),
        total: total.into(),
    })
}

/// Tells the automations of the server that the member has more tickets.
fn tell_tickets(lottery: &Model, request: &purchase::Model, counted: &Counted) {
    let event = BusinessEvent::LotteryTicketsBought {
        lottery_id: lottery.id.clone(),
        title: lottery.title.clone(),
        user_id: request.user_id.clone(),
        tickets: request.tickets.into(),
        held: counted.held,
        total: counted.total,
    };
    announce(&lottery.guild_id, &event);
}

pub async fn decide(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(asked): Path<RequestInPath>,
) -> Result<Response, Failure> {
    let is_accepted = match asked.decision.as_str() {
        "accept" => true,
        "reject" => false,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let db = &engine.db;
    let (_, lottery) = find_lottery(db, &member, &asked.lottery_id).await?;
    let request = search!(Entity =>
        Id eq asked.request_id.as_str(), LotteryId eq lottery.id.as_str(), Status eq "PENDING")
    .first(db)
    .await?
    .ok_or_else(|| conflict("lot_request_not_pending"))?;

    to_the_end(async move {
        let db = &engine.db;
        let staff_id = member.session.user_id.as_str();
        let action = if is_accepted {
            let counted = accept(db, &request, staff_id).await?;
            tell_tickets(&lottery, &request, &counted);
            announcement::refresh_later(db, &lottery.id);
            "Billet de loterie accepté"
        } else {
            mark(db, &request.id, "REJECTED", staff_id).await?;
            "Billet de loterie refusé"
        };
        let details = format!("« {} », demande {}", lottery.title, request.id);
        record_write(&engine, &member, action, &details).await;
        notices::tell_decision(db, &lottery, &request, is_accepted, staff_id).await;
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
