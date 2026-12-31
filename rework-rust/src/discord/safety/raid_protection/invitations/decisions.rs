//! The two buttons under a request: approve, reject.
// Bot: interactionHandler.ts, `invite_approve` and `invite_reject`.
use super::{APPROVE, REJECT};
use crate::cards::{self, Decision};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    screens::panels::{DANGER, SUCCESS},
    sending::calls::ComponentCall,
};
use entities_protection::invite_approval_request::Model;
use guild_moderation::bot_texts::said;
use guild_raid_protection::invites::request_decisions::settle;

pub async fn approve(call: &ComponentCall) -> Result<(), Failed> {
    decide(call, APPROVE, true).await
}

pub async fn reject(call: &ComponentCall) -> Result<(), Failed> {
    decide(call, REJECT, false).await
}

async fn decide(call: &ComponentCall, prefix: &str, is_approved: bool) -> Result<(), Failed> {
    let request_id = call.custom_id.strip_prefix(prefix);
    let (Some(guild_id), Some(request_id)) = (call.guild_id.as_deref(), request_id) else {
        return Ok(());
    };
    let answer = |key: &str| Message::text(said(call.lang, key, &[]));
    if !may_moderate(call, guild_id).await? {
        let answer = answer("x2_ih_no_permission");
        return call.answer_privately(&answer).await;
    }
    call.answer_later_privately().await?;
    let user_id = call.user_id.as_str();
    let db = &call.engine.db;
    let Some(request) = settle(db, guild_id, user_id, request_id, is_approved).await? else {
        return call
            .edit_answer(&answer("x2_ih_rprot_request_handled"))
            .await;
    };
    let answered = if is_approved {
        let detail = detail_of(call, &request);
        let told = said(call.lang, "x2_ih_invite_approved", &[("detail", &detail)]);
        call.edit_answer(&Message::text(told)).await
    } else {
        call.edit_answer(&answer("x2_ih_invite_rejected")).await
    };

    let (color, by) = if is_approved {
        (SUCCESS, "x2_ih_approval_approved_by")
    } else {
        (DANGER, "x2_ih_approval_rejected_by")
    };
    let decision = Decision {
        color,
        title: said(call.lang, "x2_ih_decision_field", &[]),
        text: said(call.lang, by, &[("userId", user_id)]),
    };
    cards::settle(call, Some(decision)).await;
    answered
}

/// The new invitation, or that it couldn't be made.
fn detail_of(call: &ComponentCall, request: &Model) -> String {
    match request.approved_invite_code.as_deref() {
        Some(code) => {
            let values = [("creatorId", request.creator_id.as_str()), ("code", code)];
            said(call.lang, "x2_ih_invite_new_link", &values)
        }
        None => said(call.lang, "x2_ih_invite_recreate_failed", &[]),
    }
}
