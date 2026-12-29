//! `POST /lotteries/{lottery_id}/winners/{winner_id}/reroll`: another winner for a prize
//! that wasn't given. The other prizes keep theirs.
use runique::sea_orm::{ActiveValue::Unchanged, TransactionTrait};
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use super::chance;
use crate::{
    WinnerInPath, announcement, conflict,
    drafts::{find_lottery, record_write},
    prize_payout, stored,
};
use base_database::db::now;
use base_web::response::Failure;
use entities_games::{
    lottery::{ActiveModel, Column, Entity, Model},
    lottery_winner as winner,
};
use guild_core::{access::Own, provisioning::to_the_end};

fn not_pending() -> Failure {
    conflict("lot_winner_not_pending")
}

/// Draws again for the prize of `winner_id`. The winners of the other prizes, those
/// already replaced and those who left can't win it.
async fn replace(
    db: &ADb,
    lottery_id: &str,
    winner_id: &str,
    absent: &HashSet<String>,
) -> Result<winner::Model, Failure> {
    let transaction = db.begin().await?;
    // Holds the lottery: two such draws at once don't name the same member.
    let held = Entity::update_many()
        .set(ActiveModel {
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(lottery_id))
        .filter(Column::Status.eq("DRAWN"))
        .exec(&transaction)
        .await?;
    if held.rows_affected == 0 {
        return Err(not_pending());
    }

    // Held too: a prize being given meanwhile isn't won by another.
    let winners = winner::Entity::find()
        .filter(winner::Column::LotteryId.eq(lottery_id))
        .lock_exclusive()
        .all(&transaction)
        .await?;
    let replaced = winners.iter().find(|winner| winner.id == winner_id);
    let replaced = replaced
        .filter(|winner| winner.paid_at.is_none())
        .ok_or_else(not_pending)?;
    let before = winners.iter().flat_map(|winner| {
        let earlier = winner.replaced_user_ids.iter().flatten();
        earlier.chain([&winner.user_id])
    });
    let excluded: HashSet<&str> = before.chain(absent).map(String::as_str).collect();
    let held = chance::participants(&transaction, lottery_id).await?;
    let drawn = chance::winners(&held, 1, &excluded)?;
    let user_id = drawn.first().ok_or_else(|| conflict("lot_no_candidate"))?;

    let mut earlier = replaced.replaced_user_ids.clone().unwrap_or_default();
    earlier.push(replaced.user_id.clone());
    let replaced = winner::ActiveModel {
        id: Unchanged(replaced.id.clone()),
        user_id: Set((*user_id).to_string()),
        replaced_user_ids: Set(Some(earlier)),
        attempts: Set(0),
        failure: Set(None),
        attempted_at: Set(now()),
        ..Default::default()
    };
    let replaced = replaced.update(&transaction).await?;
    transaction.commit().await?;
    Ok(replaced)
}

/// Gives the prize to its new winner, then says who it is.
async fn give_and_tell(db: &ADb, lottery: &Model, winner: &winner::Model) -> Result<(), DbErr> {
    if winner.prize_kind != stored::CUSTOM
        && let Err(error) = prize_payout::settle(db, winner).await
    {
        tracing::error!(%error, winner = %winner.id, "remise d'un lot non enregistrée");
    }
    announcement::refresh(db, &lottery.id).await;
    announcement::results::announce_replacement(db, lottery, winner).await
}

pub async fn draw_again(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(WinnerInPath {
        lottery_id,
        winner_id,
    }): Path<WinnerInPath>,
) -> Result<Response, Failure> {
    let (_, lottery) = find_lottery(&engine.db, &member, &lottery_id).await?;
    let waiting = search!(winner::Entity =>
        Id eq winner_id.as_str(), LotteryId eq lottery_id.as_str(), PaidAt isnull)
    .count(&engine.db)
    .await?;
    if waiting == 0 {
        return Err(not_pending());
    }
    to_the_end(async move {
        let db = &engine.db;
        let absent = chance::absent(db, &lottery.guild_id, &lottery.id).await?;
        let winner = replace(db, &lottery.id, &winner_id, &absent).await?;
        if let Err(error) = give_and_tell(db, &lottery, &winner).await {
            tracing::error!(%error, winner_id, "suites du nouveau tirage interrompues");
        }
        let details = format!("« {} », gagnant {winner_id}", lottery.title);
        let action = "Nouveau tirage d'un lot de loterie";
        record_write(&engine, &member, action, &details).await;
        Ok(())
    })
    .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
