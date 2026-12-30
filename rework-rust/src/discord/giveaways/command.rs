//! `/giveaway start`, `end` and `reroll`.
use runique::prelude::ADb;

use super::{failures::failed, starting::start};
use base_discord::requests::messages::Message;
use discord_shared::{
    calls::{Call, CommandCall},
    failures::Failed,
    language::{said, said_with},
};
use guild_giveaways::{draws, runs_draws};

pub async fn giveaway(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        let refusal = Message::text(said(call.lang, "gvw_cmd_guild_only"));
        return call.answer_privately(&refusal).await;
    };
    call.answer_later_privately().await?;
    let told = if !may_run_draws(call, guild_id).await? {
        said(call.lang, "gvw_cmd_forbidden")
    } else {
        match call.path().first() {
            Some(&"start") => start(call, guild_id).await?,
            Some(&"end") => end(call, guild_id).await?,
            Some(&"reroll") => draw_again(call, guild_id).await?,
            _ => return Ok(()),
        }
    };
    call.edit_answer(&Message::text(told)).await
}

/// Those who administer the server, may manage its messages, or hold a role it named.
pub async fn may_run_draws(call: &Call, guild_id: &str) -> Result<bool, Failed> {
    if call.is_privileged {
        return Ok(true);
    }
    let db: &ADb = &call.engine.db;
    runs_draws(db, guild_id, &call.user_id)
        .await
        .map_err(failed)
}

async fn end(call: &CommandCall, guild_id: &str) -> Result<String, Failed> {
    let id = call.text("id").unwrap_or_default().trim();
    let Some(draw) = draws::named(&call.engine.db, guild_id, id).await? else {
        return Ok(said(call.lang, "gvw_cmd_not_found"));
    };
    if draw.ended {
        return Ok(said(call.lang, "gvw_cmd_already_ended"));
    }
    let held_on = draws::held_on(&draw).await;
    let held_on = held_on.map_err(|error| failed(error.into()))?;
    let is_ended = draws::end_draw(&call.engine, &held_on, draw).await;
    if !is_ended.map_err(failed)? {
        return Ok(said(call.lang, "gvw_err_guild"));
    }
    Ok(with_id(call, "gvw_cmd_ended", id))
}

async fn draw_again(call: &CommandCall, guild_id: &str) -> Result<String, Failed> {
    let id = call.text("id").unwrap_or_default().trim();
    let Some(draw) = draws::named(&call.engine.db, guild_id, id).await? else {
        return Ok(said(call.lang, "gvw_cmd_not_found"));
    };
    if !draw.ended {
        return Ok(said(call.lang, "gvw_cmd_not_ended"));
    }
    let is_drawn = draws::draw_one_more(&call.engine, draw).await;
    if !is_drawn.map_err(failed)? {
        return Ok(said(call.lang, "gvw_btn_reroll_none"));
    }
    Ok(with_id(call, "gvw_cmd_rerolled", id))
}

/// A text that names a draw, by an identifier easy to copy.
pub fn with_id(call: &Call, text: &str, id: &str) -> String {
    said_with(call.lang, text, &[("id", &format!("`{id}`"))])
}
