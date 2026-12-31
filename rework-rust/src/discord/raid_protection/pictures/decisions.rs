//! The two buttons under a doubtful picture: it is refused from now on, or harmless.
// Bot: interactionHandler.ts, `vision_confirm` and `vision_dismiss`.
use crate::{
    cards::{self, Decision},
    failed,
};
use base_discord::requests::messages::Message;
use discord_shared::{
    calls::ComponentCall,
    failures::Failed,
    moderators::may_moderate,
    panels::{DANGER, SUCCESS},
};
use guild_moderation::bot_texts::said;
use guild_raid_protection::content::vision::review_decisions::{Settled, settle};

/// The identifier of the review follows.
pub const CONFIRM: &str = "rprot:vision_confirm:";
pub const DISMISS: &str = "rprot:vision_dismiss:";

pub async fn confirm(call: &ComponentCall) -> Result<(), Failed> {
    decide(call, CONFIRM, true).await
}

pub async fn dismiss(call: &ComponentCall) -> Result<(), Failed> {
    decide(call, DISMISS, false).await
}

async fn decide(call: &ComponentCall, prefix: &str, is_refused: bool) -> Result<(), Failed> {
    let review_id = call.custom_id.strip_prefix(prefix);
    let (Some(guild_id), Some(review_id)) = (call.guild_id.as_deref(), review_id) else {
        return Ok(());
    };
    let named = |key: &str, values: &[(&str, &str)]| said(call.lang, key, values);
    if !may_moderate(call, guild_id).await? {
        let answer = Message::text(named("x2_ih_no_permission", &[]));
        return call.answer_privately(&answer).await;
    }
    call.answer_later_privately().await?;
    let (db, user_id) = (&call.engine.db, call.user_id.as_str());
    let settled = settle(db, guild_id, user_id, review_id, is_refused).await;
    let sanction = match settled.map_err(failed)? {
        Settled::Done { sanction, .. } => sanction,
        Settled::Unknown => return refuse(call, "x9_vision_err_review_not_found").await,
        Settled::AlreadyHandled => return refuse(call, "x9_vision_err_already_handled").await,
    };
    let answer = if is_refused {
        let sanction = sanction.map_or_else(String::new, |sanction| {
            named("x2_ih_vision_sanctioned", &[("sanction", &sanction)])
        });
        named("x2_ih_vision_confirmed", &[("sanction", &sanction)])
    } else {
        named("x2_ih_vision_dismissed", &[])
    };
    let answered = call.edit_answer(&Message::text(answer)).await;

    let (color, by) = if is_refused {
        (DANGER, "x2_ih_vision_decision_confirmed")
    } else {
        (SUCCESS, "x2_ih_vision_decision_dismissed")
    };
    let decision = Decision {
        color,
        title: named("x2_ih_decision_field", &[]),
        text: named(by, &[("userId", user_id)]),
    };
    cards::settle(call, Some(decision)).await;
    answered
}

/// Nothing is left to decide: the buttons go.
async fn refuse(call: &ComponentCall, key: &str) -> Result<(), Failed> {
    let why = said(call.lang, key, &[]);
    let answered = call.edit_answer(&Message::text(format!("ℹ️ {why}"))).await;
    cards::settle(call, None).await;
    answered
}
