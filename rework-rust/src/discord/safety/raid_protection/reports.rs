//! The buttons of an incident of reports: the staff accepts it, or refuses it with a note
//! of its own. Those of a single report, from before the incidents, decide it whole.
// Bot: interactionHandler.ts, `rprot:incident_…`, `rprot:report_…`, `incident_refuse:`;
// reportInteractions.ts, `handleIncidentButton`, `handleIncidentRefuseModal`.
use runique::prelude::{DbErr, tracing};

use crate::cards;
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    screens::{
        forms::{Form, TextField},
        panels::SUCCESS,
    },
    sending::calls::{Call, ComponentCall, FormCall},
};
use guild_moderation::{applied_sanctions::Person, bot_texts::said};
use guild_raid_protection::incidents::{Decision, LONGEST_NOTE, settle, settle_report};

pub const ACCEPT: &str = "rprot:incident_accept:";
pub const REFUSE: &str = "rprot:incident_refuse:";
/// The form of a refusal: the incident.
pub const REFUSAL: &str = "incident_refuse:";
pub const RESOLVE_ONE: &str = "rprot:report_resolve:";
pub const DISMISS_ONE: &str = "rprot:report_dismiss:";

/// The field of the form.
const NOTE: &str = "note";
const GREY: u32 = 0x99_aa_b5;
/// The same in every language, as it always was.
const NOT_ALLOWED: &str = "❌ Tu n'as pas les permissions nécessaires.";

pub async fn accept(call: &ComponentCall) -> Result<(), Failed> {
    let incident_id = call.custom_id.strip_prefix(ACCEPT);
    let (Some(guild_id), Some(incident_id)) = (call.guild_id.as_deref(), incident_id) else {
        return Ok(());
    };
    if !may_moderate(call, guild_id).await? {
        return refuse_access(call).await;
    }
    decide(call, incident_id, decision(call, guild_id, true)).await
}

/// Asks for the note first.
pub async fn refuse(call: &ComponentCall) -> Result<(), Failed> {
    let incident_id = call.custom_id.strip_prefix(REFUSE);
    let (Some(guild_id), Some(incident_id)) = (call.guild_id.as_deref(), incident_id) else {
        return Ok(());
    };
    if !may_moderate(call, guild_id).await? {
        return refuse_access(call).await;
    }
    let text = |key: &str| said(call.lang, key, &[]);
    let note = TextField::paragraph(NOTE)
        .optional()
        .hint(text("rpi_refuse_note_placeholder"))
        .at_most(LONGEST_NOTE);
    let form = Form::new(
        format!("{REFUSAL}{incident_id}"),
        text("rpi_refuse_modal_title"),
    )
    .with(text("rpi_refuse_note_label"), note);
    call.open_form(&form).await
}

pub async fn refused(call: &FormCall) -> Result<(), Failed> {
    let incident_id = call.custom_id.strip_prefix(REFUSAL);
    let (Some(guild_id), Some(incident_id)) = (call.guild_id.as_deref(), incident_id) else {
        return Ok(());
    };
    if !may_moderate(call, guild_id).await? {
        return call.answer_privately(&Message::text(NOT_ALLOWED)).await;
    }
    let decision = Decision {
        note: call.text(NOTE),
        ..decision(call, guild_id, false)
    };
    decide(call, incident_id, decision).await
}

pub async fn resolve_one(call: &ComponentCall) -> Result<(), Failed> {
    decide_one(call, RESOLVE_ONE, true).await
}

pub async fn dismiss_one(call: &ComponentCall) -> Result<(), Failed> {
    decide_one(call, DISMISS_ONE, false).await
}

fn decision<'a>(call: &Call, guild_id: &'a str, is_accepted: bool) -> Decision<'a> {
    Decision {
        guild_id,
        moderator: Person::new(call.user_id.as_str(), call.user_tag()),
        is_accepted,
        note: None,
    }
}

/// The message of the incident is closed with the decision.
async fn decide(call: &Call, incident_id: &str, decision: Decision<'_>) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let is_accepted = decision.is_accepted;
    let answer = match settle(&call.engine.db, incident_id, decision).await {
        Ok(Some(_)) if is_accepted => said(call.lang, "rpi_done_accepted", &[]),
        Ok(Some(_)) => said(call.lang, "rpi_done_refused", &[]),
        Ok(None) => said(call.lang, "rpi_already_handled", &[]),
        Err(error) => broken(call, incident_id, &error),
    };
    call.edit_answer(&Message::text(answer)).await
}

async fn decide_one(call: &ComponentCall, prefix: &str, is_accepted: bool) -> Result<(), Failed> {
    let report_id = call.custom_id.strip_prefix(prefix);
    let (Some(guild_id), Some(report_id)) = (call.guild_id.as_deref(), report_id) else {
        return Ok(());
    };
    if !may_moderate(call, guild_id).await? {
        return refuse_access(call).await;
    }
    call.answer_later_privately().await?;
    let answer = |key: &str| Message::text(said(call.lang, key, &[]));
    let decision = decision(call, guild_id, is_accepted);
    let decided = settle_report(&call.engine.db, report_id, decision).await?;
    if decided.is_none() {
        return call.edit_answer(&answer("x2_ih_report_handled")).await;
    }
    let (told, color, by) = if is_accepted {
        ("x2_ih_report_resolved", SUCCESS, "x2_ih_report_treated_by")
    } else {
        ("x2_ih_report_dismissed", GREY, "x2_ih_report_rejected_by")
    };
    let answered = call.edit_answer(&answer(told)).await;
    let shown = cards::Decision {
        color,
        title: said(call.lang, "x2_ih_report_treatment_field", &[]),
        text: said(call.lang, by, &[("userId", &call.user_id)]),
    };
    cards::settle(call, Some(shown)).await;
    answered
}

async fn refuse_access(call: &Call) -> Result<(), Failed> {
    let refusal = said(call.lang, "x2_ih_no_permission", &[]);
    call.answer_privately(&Message::text(refusal)).await
}

fn broken(call: &Call, incident_id: &str, error: &DbErr) -> String {
    tracing::error!(%error, incident_id, "incident de signalement non traité");
    format!("❌ {}", said(call.lang, "rpi_err_generic", &[]))
}
