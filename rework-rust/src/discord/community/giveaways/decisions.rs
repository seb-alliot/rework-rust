//! What the staff does with the winners drawn: accepting them, or drawing one more.
use super::{
    APPROVE, DRAW_AGAIN,
    buttons::{draw_in, refuse_outside},
    command::may_run_draws,
};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::said,
    sending::calls::{Call, ComponentCall},
};
use guild_giveaways::{draws, is_moderator, settings::language};

pub async fn approve(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return refuse_outside(call).await;
    };
    call.update_later().await?;
    if !may_decide(call, guild_id).await? {
        let lang = language(&call.engine, guild_id).await;
        let refusal = format!("❌ {}", said(lang, "gvw_btn_forbidden_approve"));
        return call.answer_privately(&Message::text(refusal)).await;
    }
    draws::approve(&call.engine, guild_id, draw_in(call, APPROVE))
        .await
        .map_err(Failed::from)
}

pub async fn draw_again(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return refuse_outside(call).await;
    };
    call.answer_later_privately().await?;
    let lang = language(&call.engine, guild_id).await;
    let (mark, text) = if !may_decide(call, guild_id).await? {
        ("❌", "gvw_btn_forbidden_reroll")
    } else if is_drawn(call, guild_id).await? {
        ("✅", "gvw_btn_reroll_done")
    } else {
        ("❌", "gvw_btn_reroll_none")
    };
    let told = format!("{mark} {}", said(lang, text));
    call.edit_answer(&Message::text(told)).await
}

async fn is_drawn(call: &ComponentCall, guild_id: &str) -> Result<bool, Failed> {
    let id = draw_in(call, DRAW_AGAIN);
    let Some(draw) = draws::named(&call.engine.db, guild_id, id).await? else {
        return Ok(false);
    };
    draws::draw_one_more(&call.engine, draw)
        .await
        .map_err(Failed::from)
}

/// The moderators, and those who run the draws: who starts one must be able to accept its
/// winners.
async fn may_decide(call: &Call, guild_id: &str) -> Result<bool, Failed> {
    Ok(
        is_moderator(&call.engine.db, guild_id, &call.role_ids).await?
            || may_run_draws(call, guild_id).await?,
    )
}
