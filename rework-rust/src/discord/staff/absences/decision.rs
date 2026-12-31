//! The buttons that accept or refuse an absence, in the private message of the superior
//! chosen (`staffLeadershipService.ts`, `handleAbsenceDecisionButton`). They alone decide
//! here; those who moderate the section do it from the dashboard.
use runique::prelude::*;

use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use entities_team::{staff_absence as absence, staff_absence::AbsenceStatus};
use guild_absences::{Changed, Decision, change, tell_away};
use guild_core::language;

/// Then the absence and the status, as `guild_absences` writes them.
pub const BUTTON: &str = "absence:decide:";

pub async fn decide(call: &ComponentCall) -> Result<(), Failed> {
    let named = call.custom_id.strip_prefix(BUTTON);
    let Some((absence_id, status)) = named.and_then(|named| named.split_once(':')) else {
        return Ok(());
    };
    let (status, told) = match status {
        "APPROVED" => (AbsenceStatus::Approved, "y6_staff_absence_approved"),
        "REJECTED" => (AbsenceStatus::Rejected, "y6_staff_absence_rejected"),
        _ => return Ok(()),
    };
    let db = &call.engine.db;
    let absence = absence::Entity::find_by_id(absence_id).one(db).await?;
    let absence = absence.filter(|absence| is_theirs(absence, &call.user_id));
    let Some(absence) = absence else {
        let refusal = said(call.lang, "y6_staff_absence_not_yours");
        return call.answer_privately(&Message::text(refusal)).await;
    };

    call.update_later().await?;
    let guild_id = absence.guild_id.as_str();
    // The message is private: it speaks the language of the server the absence is of.
    let lang = language::spoken_on(db, guild_id).await;
    let decision = Decision {
        status,
        by: &call.user_id,
        note: None,
    };
    let may = |absence: &absence::Model| {
        absence.status == AbsenceStatus::Pending && is_theirs(absence, &call.user_id)
    };
    match change(&call.engine, guild_id, &absence.id, &decision, may).await? {
        Changed::Now(decided, away) => {
            call.settle(said(lang, told)).await?;
            tell_away(db, guild_id, &decided, away.as_deref(), &call.user_id).await;
        }
        Changed::Refused | Changed::Unknown => {
            let without_buttons = Message::default().with_components(Vec::new());
            call.update(without_buttons).await?;
            let handled = said(lang, "y6_staff_absence_handled");
            call.follow_up_privately(&Message::text(handled)).await?;
        }
    }
    Ok(())
}

fn is_theirs(absence: &absence::Model, user_id: &str) -> bool {
    absence.superior_user_id.as_deref() == Some(user_id)
}
