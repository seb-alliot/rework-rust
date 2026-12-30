//! `POST /lotteries/{lottery_id}/requests/{request_id}/{decision}`: tickets paid outside
//! Discord, which count once the staff accepts them, here or [`on_discord`].
mod notices;
mod on_discord;

use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
};

use super::{
    announcement, conflict,
    drafts::{find_lottery, record_write},
    tickets::{
        Refusal, Stopped,
        counting::{self, Counted, Until},
    },
};
use base_database::db::now;
use base_web::response::Failure;
use entities_games::{
    lottery::Model,
    lottery_purchase::{self as purchase, ActiveModel, Column, Entity},
};
use guild_core::{access::Own, provisioning::to_the_end};

pub(super) use notices::{expire_notices_aside, post as post_notice};
pub use on_discord::{Decided, decide_on_discord};

#[derive(Deserialize)]
pub struct RequestInPath {
    lottery_id: String,
    request_id: String,
    /// `accept` or `reject`.
    decision: String,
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

/// The request, while it waits for an answer.
async fn pending(
    db: &ADb,
    lottery_id: &str,
    request_id: &str,
) -> Result<Option<purchase::Model>, DbErr> {
    search!(Entity => Id eq request_id, LotteryId eq lottery_id, Status eq "PENDING")
        .first(db)
        .await
}

/// Moves the request from waiting to `status`, once.
async fn mark<C: ConnectionTrait>(
    db: &C,
    request_id: &str,
    status: &str,
    staff_id: &str,
) -> Result<(), Stopped> {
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
        return Err(Refusal::AlreadyDecided.into());
    }
    Ok(())
}

/// Counts the tickets of the request, within the limits of the lottery and of the member.
/// The lottery is held meanwhile, as for a purchase.
async fn accept(db: &ADb, request: &purchase::Model, staff_id: &str) -> Result<Counted, Stopped> {
    let tickets = request.tickets;
    let transaction = db.begin().await?;
    let held = counting::hold(&transaction, &request.lottery_id, tickets, Until::ItsDraw).await?;
    counting::check_left(&held, 0)?;
    mark(&transaction, &request.id, "PAID", staff_id).await?;
    let counted = counting::add_to_member(&transaction, &held, &request.user_id, tickets).await?;
    transaction.commit().await?;
    Ok(counted)
}

/// Accepts or refuses the request, from the dashboard or from its notice, and has the
/// announcement count its tickets.
async fn settle(
    db: &ADb,
    lottery: &Model,
    request: &purchase::Model,
    is_accepted: bool,
    staff_id: &str,
) -> Result<(), Stopped> {
    if !is_accepted {
        return mark(db, &request.id, "REJECTED", staff_id).await;
    }
    let counted = accept(db, request, staff_id).await?;
    counting::tell(lottery, &request.user_id, request.tickets, &counted);
    announcement::refresh_later(db, &lottery.id);
    Ok(())
}

/// The same reasons, as the pages know them.
fn told_to_pages(stopped: Stopped) -> Failure {
    match stopped {
        Stopped::Failed(error) => Failure::Db(error),
        Stopped::Refused(refusal) => conflict(match refusal {
            Refusal::Closed => "lot_not_open",
            Refusal::SoldOut => "lot_request_sold_out",
            Refusal::Limit => "lot_request_limit",
            _ => "lot_request_not_pending",
        }),
    }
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
    let request = pending(db, &lottery.id, &asked.request_id).await?;
    let request = request.ok_or_else(|| conflict("lot_request_not_pending"))?;

    to_the_end(async move {
        let db = &engine.db;
        let staff_id = member.session.user_id.as_str();
        settle(db, &lottery, &request, is_accepted, staff_id)
            .await
            .map_err(told_to_pages)?;
        let action = if is_accepted {
            "Billet de loterie accepté"
        } else {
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
