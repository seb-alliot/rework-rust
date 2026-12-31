//! The staff accepts the winners of a draw: they are paid and named.
use runique::{prelude::*, sea_orm::TransactionTrait};

use crate::draws::{
    display::{
        announcement::{self, Over},
        look::Look,
    },
    ending::prizes,
    held_on, mentions, say, write_over,
};
use base_database::{data_server::data_server, db::now};
use base_web::response::Failure;
use entities_community_life::giveaway::{ActiveModel, Column, Entity, Model};

/// Accepts the winners waiting for it. Nothing happens to a draw without any: someone else
/// accepted them already.
pub async fn approve(engine: &AEngine, guild_id: &str, giveaway_id: &str) -> Result<(), Failure> {
    let data_id = data_server(&engine.db, guild_id).await;
    let Some(accepted) = accept(&engine.db, &data_id, giveaway_id).await? else {
        return Ok(());
    };
    let follow_up = follow_up(engine.clone(), accepted);
    // Set apart: the prizes must not be cut halfway.
    match tokio::spawn(follow_up).await {
        Ok(done) => done,
        Err(error) => {
            tracing::error!(%error, "suite de la validation du giveaway interrompue");
            Ok(())
        }
    }
}

struct Accepted {
    draw: Model,
    /// Those of an earlier acceptance included.
    winners: Vec<String>,
    /// Those yet to be paid.
    new_winners: Vec<String>,
}

/// Held as every other change of the winners: they are only taken from those waiting once.
async fn accept(db: &ADb, data_id: &str, giveaway_id: &str) -> Result<Option<Accepted>, DbErr> {
    let transaction = db.begin().await?;
    let held = search!(Entity => Id eq giveaway_id, GuildId eq data_id)
        .into_select()
        .lock_exclusive()
        .one(&transaction)
        .await?;
    let is_waiting = |held: &Model| held.ended && held.validation_status == "PENDING";
    let Some(mut draw) = held.filter(is_waiting) else {
        return Ok(None);
    };
    let mut winners = draw.winners.take().unwrap_or_default();
    let mut new_winners = Vec::new();
    for user_id in draw.pending_winners.take().unwrap_or_default() {
        if !winners.contains(&user_id) {
            winners.push(user_id.clone());
            new_winners.push(user_id);
        }
    }
    let change = ActiveModel {
        validation_status: Set("APPROVED".to_string()),
        winners: Set(Some(winners.clone())),
        pending_winners: Set(Some(Vec::new())),
        updated_at: Set(now()),
        ..Default::default()
    };
    Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(draw.id.as_str()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(Some(Accepted {
        draw,
        winners,
        new_winners,
    }))
}

async fn follow_up(engine: AEngine, accepted: Accepted) -> Result<(), Failure> {
    let Accepted {
        draw,
        winners,
        new_winners,
    } = &accepted;
    let guild_id = held_on(draw).await.unwrap_or_else(|error| {
        tracing::warn!(%error, giveaway = %draw.id, "serveur du giveaway non lu");
        draw.guild_id.clone()
    });
    prizes::give_out(&engine, &guild_id, draw, new_winners).await;

    let look = Look::read(&engine, &guild_id, draw).await?;
    let named = if winners.is_empty() {
        look.lang.get("bot.gvw_none").into_owned()
    } else {
        mentions(winners)
    };
    let told = Over {
        color: "embedColorValidated",
        label: "bot.gvw_label_winners_validated",
        winners: &named,
        buttons: announcement::ended_buttons(draw, &look, "bot.gvw_btn_ended_validated"),
    };
    write_over(draw, announcement::over(draw, &look, told)).await;
    let text = if winners.is_empty() {
        "bot.gvw_validated_none"
    } else {
        "bot.gvw_validated_announce"
    };
    let text = look.lang.get(text);
    let text = text
        .replace("{winners}", &named)
        .replace("{prize}", &draw.prize);
    say(&draw.channel_id, &text).await;
    Ok(())
}
