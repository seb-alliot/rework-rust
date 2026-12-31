//! A draw ends, its time come, from `/giveaway end` or by
//! `POST /giveaways/{giveaway_id}/end`: the winners are drawn at once, paid, and named
//! where the draw is held; or first shown to the staff, when it has its word.
use runique::{prelude::*, sea_orm::TransactionTrait};

use crate::draws::{
    Doing, DrawInPath,
    display::{
        announcement::{self, Over},
        look::Look,
        server_texts,
    },
    draw_of,
    ending::{drawing::winners_among, prizes},
    held_on, mentions, say, write_over,
};
use base_bot::told::business_events::{BusinessEvent, announce};
use base_database::db::now;
use base_discord::server_content::server;
use base_web::response::{Failure, succeeded};
use entities_community_life::giveaway::{ActiveModel, Column, Entity, Model};
use guild_core::{access::Own, mirrored_events};

/// `POST /giveaways/{giveaway_id}/end`
pub async fn end(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(DrawInPath { giveaway_id }): Path<DrawInPath>,
) -> Result<Response, Failure> {
    let draw = draw_of(&engine.db, &member, Doing::RunningDraws, &giveaway_id).await?;
    if draw.ended {
        return Err(Failure::because(
            StatusCode::CONFLICT,
            "api.giveaway_already_ended",
        ));
    }
    let guild_id = held_on(&draw).await?;
    if !end_draw(&engine, &guild_id, draw).await? {
        return Err(Failure::unknown("api.guild_not_found"));
    }
    Ok(succeeded())
}

/// Ends the draw held on the server: draws its winners, pays and names them. `false` when
/// the bot is no longer there, and the draw stays open. A draw ended meanwhile is left to
/// who ended it.
pub async fn end_draw(engine: &AEngine, guild_id: &str, mut draw: Model) -> Result<bool, Failure> {
    let server = server::server(guild_id).await?;
    let Some(server) = &*server else {
        return Ok(false);
    };
    let look = Look::read(engine, guild_id, &draw).await?;
    let most = usize::try_from(draw.winner_count).unwrap_or(0);
    let winners = loop {
        let entrants = draw.participants.clone().unwrap_or_default();
        let winners = winners_among(engine, guild_id, &draw, &look, entrants, most).await?;
        match close(&engine.db, &draw.id, &winners).await? {
            Closing::Done(held) => {
                draw = held;
                break winners;
            }
            Closing::WithoutAWinner(held) => draw = held,
            Closing::AlreadyOver => return Ok(true),
        }
    };
    let ended = Ended {
        engine: engine.clone(),
        guild_id: guild_id.to_string(),
        server: server.name.clone(),
        draw,
        look,
        winners,
    };
    // Set apart: a page closed meanwhile must not cut the prizes halfway.
    if let Err(error) = tokio::spawn(ended.follow_up()).await {
        tracing::error!(%error, "suite du giveaway interrompue");
    }
    Ok(true)
}

/// What came of closing a draw, with the draw as it is now.
enum Closing {
    Done(Model),
    /// One of those drawn left the draw meanwhile: others have to be drawn.
    WithoutAWinner(Model),
    AlreadyOver,
}

/// Ends the draw with its winners. The button, the task and the dashboard may all end it
/// at once: only the first goes on.
async fn close(db: &ADb, giveaway_id: &str, winners: &[String]) -> Result<Closing, DbErr> {
    let transaction = db.begin().await?;
    let held = Entity::find_by_id(giveaway_id)
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let Some(held) = held.filter(|held| !held.ended) else {
        return Ok(Closing::AlreadyOver);
    };
    let entered = held.participants.as_deref().unwrap_or_default();
    if !winners.iter().all(|winner| entered.contains(winner)) {
        return Ok(Closing::WithoutAWinner(held));
    }
    let winners = Set(Some(winners.to_vec()));
    let ended = ActiveModel {
        ended: Set(true),
        updated_at: Set(now()),
        ..Default::default()
    };
    let ended = if held.need_validation {
        ActiveModel {
            validation_status: Set("PENDING".to_string()),
            pending_winners: winners,
            ..ended
        }
    } else {
        ActiveModel {
            validation_status: Set("APPROVED".to_string()),
            winners,
            ..ended
        }
    };
    Entity::update_many()
        .set(ended)
        .filter(Column::Id.eq(giveaway_id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(Closing::Done(held))
}

/// A draw just ended.
struct Ended {
    engine: AEngine,
    guild_id: String,
    server: String,
    draw: Model,
    look: Look,
    winners: Vec<String>,
}

impl Ended {
    async fn follow_up(self) {
        let (draw, look, guild_id) = (&self.draw, &self.look, self.guild_id.as_str());
        mirrored_events::remove(guild_id, draw.discord_event_id.as_deref()).await;
        let named = if self.winners.is_empty() {
            look.lang.get("bot.gvw_no_entrant").into_owned()
        } else {
            mentions(&self.winners)
        };
        if draw.need_validation {
            let told = Over {
                color: "embedColorPending",
                label: "bot.gvw_label_winners_pending",
                winners: &named,
                buttons: announcement::decision_buttons(draw, look, "bot.gvw_btn_approve_many"),
            };
            write_over(draw, announcement::over(draw, look, told)).await;
            let text = look.lang.get("bot.gvw_announce_pending");
            let text = text
                .replace("{prize}", &draw.prize)
                .replace("{winners}", &named);
            say(&draw.channel_id, &text).await;
            self.tell_workflows();
            return;
        }

        prizes::give_out(&self.engine, guild_id, draw, &self.winners).await;
        let told = Over {
            color: "embedColorEnded",
            label: "bot.gvw_label_winners",
            winners: &named,
            buttons: announcement::ended_buttons(draw, look, "bot.gvw_btn_ended"),
        };
        write_over(draw, announcement::over(draw, look, told)).await;
        self.tell_workflows();
        if let Some(text) = server_texts::result(draw, look, &self.winners, &self.server) {
            say(&draw.channel_id, &text).await;
        }
    }

    /// Even while the staff has yet to accept the winners: the draw is over.
    fn tell_workflows(&self) {
        let count = |ids: usize| i64::try_from(ids).unwrap_or(i64::MAX);
        let event = BusinessEvent::GiveawayEnded {
            giveaway_id: self.draw.id.clone(),
            prize: self.draw.prize.clone(),
            channel_id: self.draw.channel_id.clone(),
            participant_count: count(self.draw.participants.as_ref().map_or(0, Vec::len)),
            winner_count: count(self.winners.len()),
        };
        announce(&self.guild_id, &event);
    }
}
