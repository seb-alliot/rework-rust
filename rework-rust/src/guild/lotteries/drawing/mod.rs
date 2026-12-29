//! `POST /lotteries/{lottery_id}/draw`: the draw, ahead of its time. The bot draws by
//! itself the lotteries whose time has come.
pub mod another_winner;
mod chance;

use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use super::{
    LotteryInPath, announcement, conflict,
    drafts::{find_lottery, record_write},
    prize_payout, requests, stored,
};
use base_database::db::now;
use base_web::response::Failure;
use entities_games::{
    lottery::{ActiveModel, Column, Entity, Model},
    lottery_winner as winner,
};
use guild_core::{access::Own, provisioning::to_the_end};

/// Draws the winners and closes the sales in one go: a purchase under way waits for it
/// and is then refused. Gives the lottery as it is once drawn; `None` when it wasn't
/// open.
async fn draw_winners(
    db: &ADb,
    lottery: &Model,
    absent: &HashSet<String>,
) -> Result<Option<Model>, Failure> {
    let transaction = db.begin().await?;
    let claimed = Entity::update_many()
        .set(ActiveModel {
            status: Set("DRAWN".to_string()),
            drawn_at: Set(Some(now())),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(lottery.id.as_str()))
        .filter(Column::Status.eq("OPEN"))
        .exec(&transaction)
        .await?;
    if claimed.rows_affected == 0 {
        return Ok(None);
    }
    requests::close_pending(&transaction, &lottery.id).await?;

    // Read again under the lock: the last tickets sold count.
    let Some(drawn) = Entity::find_by_id(&lottery.id).one(&transaction).await? else {
        return Ok(None);
    };
    let held = chance::participants(&transaction, &lottery.id).await?;
    let prizes = stored::prizes(&drawn.prizes);
    let absent: HashSet<&str> = absent.iter().map(String::as_str).collect();
    let winners = chance::winners(&held, prizes.len(), &absent)?;
    let mut rows = Vec::with_capacity(winners.len());
    for (rank, (user_id, prize)) in (1..).zip(winners.iter().zip(&prizes)) {
        rows.push(winner::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            lottery_id: Set(drawn.id.clone()),
            guild_id: Set(drawn.guild_id.clone()),
            rank: Set(rank),
            user_id: Set((*user_id).to_string()),
            prize: Set(serde_json::to_value(prize)?),
            prize_kind: Set(prize.kind().to_string()),
            replaced_user_ids: Set(Some(Vec::new())),
            attempts: Set(0),
            attempted_at: Set(now()),
            created_at: Set(now()),
            ..Default::default()
        });
    }
    if !rows.is_empty() {
        winner::Entity::insert_many(rows)
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(Some(drawn))
}

/// Gives the prizes, then says who won. The draw is made: what fails from here is only
/// logged, and the prizes left wait for the bot to try again.
async fn give_and_tell(db: &ADb, lottery: &Model) -> Result<(), DbErr> {
    announcement::planned_event::follow_aside(db, &lottery.id);
    for winner in prize_payout::waiting(db, &lottery.id).await? {
        if let Err(error) = prize_payout::settle(db, &winner).await {
            tracing::error!(%error, winner = %winner.id, "remise d'un lot non enregistrée");
        }
    }
    announcement::refresh(db, &lottery.id).await;
    let winners = announcement::winners_of(db, &lottery.id).await?;
    announcement::results::announce_all(db, lottery, &winners).await
}

pub async fn draw(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LotteryInPath { lottery_id }): Path<LotteryInPath>,
) -> Result<Response, Failure> {
    let (_, lottery) = find_lottery(&engine.db, &member, &lottery_id).await?;
    if lottery.status != "OPEN" {
        return Err(conflict("lot_not_open"));
    }
    to_the_end(async move {
        let db = &engine.db;
        let absent = chance::absent(db, &lottery.guild_id, &lottery.id).await?;
        let drawn = draw_winners(db, &lottery, &absent).await?;
        let drawn = drawn.ok_or_else(|| conflict("lot_not_open"))?;
        if let Err(error) = give_and_tell(db, &drawn).await {
            tracing::error!(%error, lottery = %drawn.id, "suites du tirage interrompues");
        }
        requests::expire_notices_aside(db, &drawn);

        let details = format!("« {} », {} tickets vendus", drawn.title, drawn.ticket_count);
        record_write(&engine, &member, "Tirage anticipé d'une loterie", &details).await;
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
