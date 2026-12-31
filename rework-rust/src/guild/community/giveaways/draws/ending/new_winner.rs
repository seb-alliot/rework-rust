//! `POST /giveaways/{giveaway_id}/reroll`, `/giveaway reroll` and the button of the staff:
//! one more winner, among those who entered and didn't win yet.
use runique::{aliases::ADb, prelude::*, sea_orm::TransactionTrait};

use crate::draws::{
    Doing, DrawInPath,
    display::{
        announcement::{self, Over},
        look::Look,
    },
    draw_of,
    ending::{drawing::winners_among, prizes},
    held_on, mentions, say, write_over,
};
use base_database::db::now;
use base_discord::server_content::channels;
use base_web::response::{Failure, succeeded};
use entities_community_life::giveaway::{ActiveModel, Column, Entity, Model};
use guild_core::access::Own;

/// `POST /giveaways/{giveaway_id}/reroll`
pub async fn draw_again(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(DrawInPath { giveaway_id }): Path<DrawInPath>,
) -> Result<Response, Failure> {
    let draw = draw_of(&engine.db, &member, Doing::RunningDraws, &giveaway_id).await?;
    if !draw.ended {
        return Err(Failure::because(
            StatusCode::CONFLICT,
            "api.giveaway_not_ended",
        ));
    }
    if !draw_one_more(&engine, draw).await? {
        return Err(Failure::because(
            StatusCode::CONFLICT,
            "api.giveaway_nobody_to_draw",
        ));
    }
    Ok(succeeded())
}

/// Draws one more winner for a draw that is over, pays and names them. `false` when nobody
/// was drawn: nobody is left, the channel is closed to the bot, or the winners changed
/// meanwhile.
pub async fn draw_one_more(engine: &AEngine, draw: Model) -> Result<bool, Failure> {
    let guild_id = held_on(&draw).await?;
    let channel = channels::to_write_in(&guild_id, &draw.channel_id).await?;
    if !draw.ended || channel.is_none() {
        return Ok(false);
    }
    let look = Look::read(engine, &guild_id, &draw).await?;
    let mut left = draw.participants.clone().unwrap_or_default();
    left.retain(|user_id| {
        let mut chosen = draw.winners.iter().chain(&draw.pending_winners).flatten();
        !chosen.any(|winner| winner == user_id)
    });
    let drawn = winners_among(engine, &guild_id, &draw, &look, left, 1).await?;
    let Some(winner) = drawn.into_iter().next() else {
        let text = look.lang.get("bot.gvw_reroll_no_candidate");
        say(&draw.channel_id, &text.replace("{prize}", &draw.prize)).await;
        return Ok(false);
    };
    let Some(winners) = add(&engine.db, &draw, &winner).await? else {
        return Ok(false);
    };
    let drawn_again = DrawnAgain {
        engine: engine.clone(),
        guild_id,
        draw,
        look,
        winner,
        winners,
    };
    // Set apart: a page closed meanwhile must not cut the prize halfway.
    if let Err(error) = tokio::spawn(drawn_again.follow_up()).await {
        tracing::error!(%error, "suite du nouveau tirage interrompue");
    }
    Ok(true)
}

/// Adds the winner to those the draw has, or to those the staff has yet to accept, and
/// gives them all. `None` when the winners aren't those `draw` was read with: a second
/// click would draw one more, and someone accepted meanwhile could win twice.
async fn add(db: &ADb, draw: &Model, winner: &str) -> Result<Option<Vec<String>>, DbErr> {
    let transaction = db.begin().await?;
    let held = Entity::find_by_id(draw.id.as_str())
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let is_as_read = |held: &Model| {
        held.ended && held.winners == draw.winners && held.pending_winners == draw.pending_winners
    };
    let Some(held) = held.filter(is_as_read) else {
        return Ok(None);
    };
    let entered = held.participants.as_deref().unwrap_or_default();
    if !entered.iter().any(|user_id| user_id == winner) {
        return Ok(None);
    }
    let is_pending = held.need_validation;
    let known = if is_pending {
        held.pending_winners
    } else {
        held.winners
    };
    let mut winners = known.unwrap_or_default();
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
                buttons: announcement::ended_buttons(draw, look, "bot.gvw_btn_ended"),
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
