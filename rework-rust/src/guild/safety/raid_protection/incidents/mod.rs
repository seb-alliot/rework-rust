//! `POST /raid-protection/reports/{report_id}/decision`: the staff accepts a report or
//! refuses it, and with it all those about the same incident. Its message is then closed,
//! who reported is told, and a silence given meanwhile is confirmed or lifted.
//!
//! The buttons of the message of an incident decide it the same way (`discord`).
mod decision;
mod preventive;
mod reporters;
mod shown;
mod staff_message;

use runique::{
    prelude::{serde_json::Value, *},
    translation::t,
};

use crate::{Doing, enter, reports::report_as_json};
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use entities_protection::member_report as report;
use guild_core::access::{InGuild, Own};
use guild_moderation::applied_sanctions::Person;

pub use decision::{Decision, LONGEST_NOTE, cleaned, settle, settle_report};
pub use preventive::PREFIX as PREVENTIVE_PREFIX;
pub use shown::{CATEGORIES, Look, OTHER, category_name, described, shortened};

#[derive(Deserialize)]
pub struct ReportInPath {
    report_id: String,
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ReportInPath { report_id }): Path<ReportInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let is_accepted = sent.get("resolved").and_then(Value::as_bool) == Some(true);
    let decided = decide(&engine, &member, &report_id, is_accepted).await?;
    Ok(answer_of("report", report_as_json(&decided)))
}

/// Decides a report once: of two decisions sent together, the second is refused.
pub async fn decide(
    engine: &AEngine,
    member: &InGuild,
    report_id: &str,
    is_accepted: bool,
) -> Result<report::Model, Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Writing).await?;
    let decision = Decision {
        guild_id: &member.guild_id,
        moderator: Person::from(member),
        is_accepted,
        note: None,
    };
    let decided = settle_report(db, report_id, decision).await?;
    decided.ok_or_else(|| {
        let why = t("api.raid_report_handled");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })
}
