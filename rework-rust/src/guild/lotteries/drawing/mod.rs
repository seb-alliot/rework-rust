//! The draw of a lottery: once its time has come, or ahead of it by
//! `POST /lotteries/{lottery_id}/draw`.
pub mod another_winner;
mod chance;

use runique::sea_orm::{Condition, TransactionTrait};
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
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
/// and is then refused. Gives the lottery as it is once drawn; `None` when it no longer
/// `may_draw`.
async fn draw_winners(
    db: &ADb,
    lottery: &Model,
    may_draw: Condition,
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
        .filter(may_draw)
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

fn is_open() -> Condition {
    Condition::all().add(Column::Status.eq("OPEN"))
}

/// Draws the lottery, gives its prizes and says who won; `None` when it no longer
/// `may_draw`.
async fn draw_and_tell(
    db: &ADb,
    lottery: &Model,
    may_draw: Condition,
) -> Result<Option<Model>, Failure> {
    let absent = chance::absent(db, &lottery.guild_id, &lottery.id).await?;
    let Some(drawn) = draw_winners(db, lottery, may_draw, &absent).await? else {
        return Ok(None);
    };
    if let Err(error) = give_and_tell(db, &drawn).await {
        tracing::error!(%error, lottery = %drawn.id, "suites du tirage interrompues");
    }
    requests::expire_notices_aside(db, &drawn);
    Ok(Some(drawn))
}

/// The open lotteries whose time has come, `most` of them, the oldest first.
pub(super) async fn due(db: &ADb, most: u64) -> Result<Vec<Model>, DbErr> {
    search!(Entity => Status eq "OPEN", EndsAt lte now(), asc EndsAt)
        .limit(most)
        .all(db)
        .await
}

/// Draws a lottery of [`due`], unless it was drawn, called off or put off since it was read.
pub(super) async fn draw_due(db: &ADb, lottery: &Model) -> Result<(), Failure> {
    let is_due = is_open().add(Column::EndsAt.lte(now()));
    if draw_and_tell(db, lottery, is_due).await?.is_some() {
        tracing::info!(lottery = %lottery.id, "loterie tirée");
    }
    Ok(())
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
        let drawn = draw_and_tell(db, &lottery, is_open()).await?;
        let drawn = drawn.ok_or_else(|| conflict("lot_not_open"))?;

        let details = format!("« {} », {} tickets vendus", drawn.title, drawn.ticket_count);
        record_write(&engine, &member, "Tirage anticipé d'une loterie", &details).await;
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
