//! The end of a raid mode: by the button of its alert, or by itself.
// Bot: raidProtectionService.ts, `autoDisableExpiredRaidModes`; interactionHandler.ts.
use runique::prelude::*;

use crate::{cards, settings};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    language::said,
    sending::calls::ComponentCall,
    server::servers::is_still_served,
};
use entities_protection::raid_protection_config::Entity;
use guild_raid_protection::emergency::on_server;

/// The server follows, which is always the one the button is on.
pub const TURN_OFF: &str = "rprot:raidmode_off:";

pub async fn turn_off(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let answer = |key: &str| Message::text(said(call.lang, key));
    if !may_moderate(call, guild_id).await? {
        let answer = answer("x2_ih_no_permission");
        return call.answer_privately(&answer).await;
    }
    call.answer_later_privately().await?;
    let engine = &call.engine;
    let found = settings::read(&engine.db, guild_id).await?;
    if !found.is_some_and(|settings| settings.raid_mode_active) {
        return call.edit_answer(&answer("x2_ih_rprot_raid_inactive")).await;
    }
    on_server::turn_raid_mode(engine, guild_id, false, &call.user_id).await?;
    let answered = call.edit_answer(&answer("x2_ih_rprot_raid_off")).await;
    cards::settle(call, None).await;
    answered
}

/// Every minute: ends those that began by themselves and lasted long enough.
pub async fn end_overdue(engine: &AEngine) -> Result<(), Failed> {
    let started = search!(Entity => RaidModeActive eq true, RaidModeManual eq false)
        .all(&engine.db)
        .await?;
    for settings in started {
        let guild_id = settings.guild_id.as_str();
        if !is_still_served(guild_id).await {
            continue;
        }
        match on_server::end_overdue_raid_mode(engine, &settings).await {
            Ok(true) => tracing::info!(guild_id, "mode raid terminé"),
            Ok(false) => {}
            Err(error) => tracing::error!(%error, guild_id, "mode raid échu non terminé"),
        }
    }
    Ok(())
}
