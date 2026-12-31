//! The buttons of an open draw: entering or leaving it, and checking its conditions.
use runique::prelude::tracing;

use super::{CHECK, JOIN};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::said,
    sending::calls::{Call, ComponentCall},
};
use guild_giveaways::{draws, settings::language};

pub async fn enter_or_leave(call: &ComponentCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(member)) = (&call.guild_id, call.described_member()) else {
        return refuse_outside(call).await;
    };
    // The conditions may take longer to read than Discord waits.
    call.answer_later_privately().await?;
    let id = draw_in(call, JOIN);
    let told = match draws::enter_or_leave(&call.engine, guild_id, id, &member).await {
        Ok(told) => told,
        Err(error) => {
            tracing::error!(%error, guild_id, "participation au giveaway non enregistrée");
            said(language(&call.engine, guild_id).await, "gvw_join_error")
        }
    };
    call.edit_answer(&Message::text(told)).await
}

pub async fn check(call: &ComponentCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(member)) = (&call.guild_id, call.described_member()) else {
        return refuse_outside(call).await;
    };
    call.answer_later_privately().await?;
    let id = draw_in(call, CHECK);
    let told = draws::check(&call.engine, guild_id, id, &member).await?;
    call.edit_answer(&Message::text(told)).await
}

/// The identifier of the draw, in the name of the button.
pub fn draw_in<'a>(call: &'a ComponentCall, prefix: &str) -> &'a str {
    let rest = call.custom_id.strip_prefix(prefix).unwrap_or_default();
    rest.split_once(':').map_or(rest, |(id, _)| id)
}

pub async fn refuse_outside(call: &Call) -> Result<(), Failed> {
    let refusal = said(call.lang, "gvw_guild_only");
    call.answer_privately(&Message::text(refusal)).await
}
