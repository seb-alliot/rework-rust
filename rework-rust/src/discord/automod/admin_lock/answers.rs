//! The buttons under a held back request, in the channel of the staff or in private, and
//! the form that says why it is decided so.
use runique::{aliases::ADb, prelude::*};

use crate::{failed, refused};
use base_discord::{
    requests::messages::Message,
    server_content::server::{self, Server},
};
use discord_shared::{
    calls::{Call, ComponentCall, FormCall},
    failures::Failed,
    forms::{Form, TextField},
    language::said,
};
use entities_kotbo_admin::admin_permission_request::{
    AdminPermissionRequestStatus as Status, Entity, Model,
};
use guild_moderation::{
    admin_lock::decision::{is_trusted, settle},
    applied_sanctions::Person,
};

/// `approve` or `reject`, then the request, follow.
pub const BUTTON: &str = "adminlock:";
pub const FORM: &str = "adminlock_modal:";
const TEXT: &str = "adminlock_input";
const LONGEST_TEXT: u16 = 500;
/// As the TypeScript bot writes it, which only logged it.
const NOT_APPLIED: &str = "❌ La demande n'a pas pu être appliquée.";

/// Whether it is approved, and the request.
fn asked(custom_id: &str, prefix: &str) -> Option<(bool, String)> {
    let (action, request_id) = custom_id.strip_prefix(prefix)?.split_once(':')?;
    let is_approved = match action {
        "approve" => true,
        "reject" => false,
        _ => return None,
    };
    (!request_id.is_empty()).then(|| (is_approved, request_id.to_string()))
}

/// A request and its server; else the text that says why it can't be decided.
type Opened = Result<(Model, Arc<Option<Server>>), &'static str>;

/// Opens the request for a member who may decide.
async fn opened(
    db: &ADb,
    user_id: &str,
    request_id: &str,
    (is_missing, is_denied): (&'static str, &'static str),
) -> Result<Opened, Failed> {
    let request = search!(Entity => Id eq request_id).first(db).await?;
    let Some(request) = request else {
        return Ok(Err(is_missing));
    };
    let found = server::server(&request.guild_id).await.map_err(refused)?;
    let Some(server) = (*found).as_ref() else {
        return Ok(Err("y1_adminlock_guild_not_found"));
    };
    if !is_trusted(db, server, user_id).await.map_err(failed)? {
        return Ok(Err(is_denied));
    }
    Ok(Ok((request, found)))
}

fn told(call: &Call, key: &str) -> Message {
    Message::text(said(call.lang, key))
}

/// Asks why, before anything is decided.
pub async fn ask_why(call: &ComponentCall) -> Result<(), Failed> {
    let Some((is_approved, request_id)) = asked(&call.custom_id, BUTTON) else {
        return Ok(());
    };
    let refusals = ("y1_adminlock_not_found_restart", "y1_adminlock_not_allowed");
    let (request, _) = match opened(&call.engine.db, &call.user_id, &request_id, refusals).await? {
        Ok(opened) => opened,
        Err(why) => return call.answer_privately(&told(call, why)).await,
    };
    if request.status != Status::Pending {
        let answer = told(call, "y1_adminlock_already_handled_info");
        return call.answer_privately(&answer).await;
    }
    let text = |key: &str| said(call.lang, &format!("y1_adminlock_modal_{key}"));
    let field = TextField::paragraph(TEXT).at_most(LONGEST_TEXT);
    let form = if is_approved {
        Form::new(format!("{FORM}approve:{request_id}"), text("approve_title"))
            .with(text("note_label"), field.optional())
    } else {
        Form::new(format!("{FORM}reject:{request_id}"), text("reject_title"))
            .with(text("reason_label"), field)
    };
    call.open_form(&form).await
}

/// Decides, does it on Discord and tells who decided what became of it.
pub async fn decide(call: &FormCall) -> Result<(), Failed> {
    let Some((is_approved, request_id)) = asked(&call.custom_id, FORM) else {
        return Ok(());
    };
    // Discord is asked several things before the answer.
    call.answer_later_privately().await?;
    let db = &call.engine.db;
    let refusals = ("y1_adminlock_not_found", "y1_adminlock_forbidden");
    let (request, found) = match opened(db, &call.user_id, &request_id, refusals).await? {
        Ok(opened) => opened,
        Err(why) => return call.edit_answer(&told(call, why)).await,
    };
    let Some(server) = (*found).as_ref() else {
        return call
            .edit_answer(&told(call, "y1_adminlock_guild_not_found"))
            .await;
    };
    let by = Person::new(call.user_id.as_str(), call.user_tag());
    let reason = call.text(TEXT).unwrap_or_default();
    let settled = settle(db, server, &request.id, &by, is_approved, reason).await;
    let answer = match settled.map_err(failed)? {
        None => {
            let why = said(call.lang, "y1_adminlock_already_handled");
            Message::text(format!("❌ {why}"))
        }
        Some(settled) if is_approved && !settled.is_applied => Message::text(NOT_APPLIED),
        Some(_) if is_approved => told(call, "y1_adminlock_approved_reply"),
        Some(_) => told(call, "y1_adminlock_rejected_reply"),
    };
    call.edit_answer(&answer).await
}
