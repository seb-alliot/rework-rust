//! `POST /giveaways/{giveaway_id}/reroll`: one more winner, among those who entered and
//! didn't win yet.
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use super::{
    Doing, DrawInPath, announcement, announcement::Over, draw_of, drawing::winners_among,
    look::Look, mentions, prizes, refused, say, write_over,
};
use base_database::db::now;
use base_discord::server_content::channels;
use base_web::response::Failure;
use entities_community_life::giveaway::{ActiveModel, Column, Entity, Model};
use guild_core::access::Own;

/// `POST /giveaways/{giveaway_id}/reroll`
pub async fn draw_again(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(DrawInPath { giveaway_id }): Path<DrawInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let nobody = || refused(StatusCode::CONFLICT, "api.giveaway_nobody_to_draw");
    let draw = draw_of(db, &member, Doing::RunningDraws, &giveaway_id).await?;
    if !draw.ended {
        return Err(refused(StatusCode::CONFLICT, "api.giveaway_not_ended"));
    }
    let channel = channels::to_write_in(guild_id, &draw.channel_id).await?;
    if channel.is_none() {
        return Err(nobody());
    }
    let look = Look::read(&engine, guild_id, &draw).await?;
    let mut left = draw.participants.clone().unwrap_or_default();
    left.retain(|user_id| {
        let mut chosen = draw.winners.iter().chain(&draw.pending_winners).flatten();
        !chosen.any(|winner| winner == user_id)
    });
    let drawn = winners_among(&engine, guild_id, &draw, &look, left, 1).await?;
    let Some(winner) = drawn.into_iter().next() else {
        let text = look.lang.get("bot.gvw_reroll_no_candidate");
        say(&draw.channel_id, &text.replace("{prize}", &draw.prize)).await;
        return Err(nobody());
    };
    let Some(winners) = add(db, &draw, &winner).await? else {
        return Err(nobody());
    };
    let drawn_again = DrawnAgain {
        engine: engine.clone(),
        guild_id: guild_id.to_string(),
        draw,
        look,
        winner,
        winners,
    };
    // Set apart: a page closed meanwhile must not cut the prize halfway.
    if let Err(error) = tokio::spawn(drawn_again.follow_up()).await {
        tracing::error!(%error, "suite du nouveau tirage interrompue");
    }
    Ok(Json(json!({ "success": true })).into_response())
}

/// Adds the winner to those the database holds now, or to those the staff has yet to
/// accept, and gives them all. `None` when another draw chose the same one meanwhile.
async fn add(db: &ADb, draw: &Model, winner: &str) -> Result<Option<Vec<String>>, DbErr> {
    let transaction = db.begin().await?;
    let held = Entity::find_by_id(draw.id.as_str())
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(held) = held.filter(|held| held.ended) else {
        return Ok(None);
    };
    let is_pending = held.need_validation;
    let known = if is_pending {
        held.pending_winners
    } else {
        held.winners
    };
    let mut winners = known.unwrap_or_default();
    if winners.iter().any(|known| known == winner) {
        return Ok(None);
    }
    winners.push(winner.to_string());
    let mut change = ActiveModel {
        updated_at: Set(now()),
        ..Default::default()
    };
    if is_pending {
        change.validation_status = Set("PENDING".to_string());
        change.pending_winners = Set(Some(winners.clone()));
    } else {
        change.validation_status = Set("APPROVED".to_string());
        change.winners = Set(Some(winners.clone()));
    }
    Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(draw.id.as_str()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(Some(winners))
}

/// A draw with one more winner.
struct DrawnAgain {
    engine: AEngine,
    guild_id: String,
    draw: Model,
    look: Look,
    winner: String,
    /// All of them, this one included.
    winners: Vec<String>,
}

impl DrawnAgain {
    async fn follow_up(self) {
        let (draw, look) = (&self.draw, &self.look);
        let winner = [self.winner.clone()];
        let named = mentions(&self.winners);
        let (told, text) = if draw.need_validation {
            let told = Over {
                color: "embedColorPending",
                label: "bot.gvw_label_winner_reroll_pending",
                winners: &named,
                buttons: announcement::decision_buttons(draw, look, "bot.gvw_btn_approve_one"),
            };
            (told, "bot.gvw_reroll_pending")
        } else {
            prizes::give_out(&self.engine, &self.guild_id, draw, &winner).await;
            let told = Over {
                color: "embedColorEnded",
                label: "bot.gvw_label_winners_reroll",
                winners: &named,
                buttons: announcement::ended_buttons(draw, look),
            };
            (told, "bot.gvw_reroll_announce")
        };
        write_over(draw, announcement::over(draw, look, told)).await;
        let text = look.lang.get(text);
        let text = text
            .replace("{winner}", &mentions(&winner))
            .replace("{prize}", &draw.prize);
        say(&draw.channel_id, &text).await;
    }
}
