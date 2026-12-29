//! What the staff writes from the dashboard: the settings, the verdicts, the questions
//! to the member and the list of those who may not appeal anymore.
// Bot: routes/dashboard/banAppeals.ts.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{
    BAN_APPEALS,
    appeals::{AppealInPath, ShownAppeal},
    decisions::{Decision, Judgement, decide as decide_appeal, items::judge_one},
    enter, more_info, remove_from_blacklist, save_settings,
};
use crate::applied_sanctions::Person;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::iso_date, sent_values::text};
use entities_sanctions::{
    ban_appeal::Model as Appeal,
    ban_appeal_sanction::{AppealItemOutcome, Model as Contested},
};
use guild_core::{
    access::{InGuild, Own},
    features::{rights::Rights, sections::Sections},
};

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// `PUT /appeals/config`
pub async fn write_settings(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    enter_with(&engine.db, &member, |rights| rights.can_configure).await?;
    if !sent.is_object() {
        return Err(refused(StatusCode::BAD_REQUEST, "api.body_empty"));
    }
    let config = save_settings(&engine, &member, &sent).await?;
    Ok(Json(json!({ "config": config })).into_response())
}

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

/// Refuses those who neither administer the dashboard nor hold `right` on the appeals:
/// moderating them isn't enough.
async fn enter_with(db: &ADb, member: &InGuild, right: fn(&Rights) -> bool) -> Result<(), Failure> {
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let sections = Sections::of_any_module(db, member).await?;
    if right(&sections.rights(BAN_APPEALS)) {
        Ok(())
    } else {
        Err(refused(StatusCode::FORBIDDEN, "api.appeals_admins_only"))
    }
}

/// `DELETE /appeals/blacklist/{user_id}`
pub async fn allow_again(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    enter_with(&engine.db, &member, |rights| rights.can_delete).await?;
    remove_from_blacklist(&engine, &member, &user_id).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// The verdict `name`, if who asks may give it: deleting a sanction for good is for the
/// administrators.
fn outcome_named(
    member: &InGuild,
    name: &str,
    unknown: impl FnOnce() -> String,
) -> Result<AppealItemOutcome, Failure> {
    let outcome: AppealItemOutcome = name
        .parse()
        .map_err(|()| Failure::refused(StatusCode::BAD_REQUEST, &unknown()))?;
    if outcome == AppealItemOutcome::Deleted && !member.access.can_manage_settings() {
        let why = "api.appeal_delete_admins_only";
        return Err(refused(StatusCode::FORBIDDEN, why));
    }
    Ok(outcome)
}

/// Judges one of the sanctions contested; the appeal stays open.
pub async fn judge_item(
    db: &ADb,
    member: &InGuild,
    (appeal_id, item_id): (&str, &str),
    outcome: &str,
    note: Option<&str>,
) -> Result<Contested, Failure> {
    enter(db, member).await?;
    let unknown = || t("api.appeal_outcome_invalid").into_owned();
    let outcome = outcome_named(member, outcome, unknown)?;
    let by = Person::from(member);
    judge_one(
        db,
        &member.guild_id,
        (appeal_id, item_id),
        outcome,
        &by,
        note,
    )
    .await
}

/// Decides on the whole appeal. `outcomes` holds the verdict on each contested sanction
/// that doesn't follow the decision.
pub async fn decide(
    db: &ADb,
    member: &InGuild,
    appeal_id: &str,
    decision: &str,
    reason: Option<&str>,
    outcomes: &[(&str, &str)],
) -> Result<Appeal, Failure> {
    enter(db, member).await?;
    let decision = Decision::named(decision)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.appeal_decision_invalid"))?;
    let reason = reason.map(str::trim).filter(|reason| !reason.is_empty());
    if decision != Decision::Accepted && reason.is_none() {
        let why = "api.appeal_refusal_reason_missing";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    let outcomes = outcomes.iter().map(|(item, outcome)| {
        let unknown = || tf("api.appeal_outcome_invalid_for", &[*item]);
        let outcome = outcome_named(member, outcome, unknown)?;
        Ok(((*item).to_string(), outcome))
    });
    let judgement = Judgement {
        appeal_id,
        decision,
        by: &Person::from(member),
        reason,
        outcomes: outcomes.collect::<Result<_, Failure>>()?,
    };
    decide_appeal(db, &member.guild_id, judgement).await
}

/// Asks the member `question`.
pub async fn ask_more(
    db: &ADb,
    member: &InGuild,
    appeal_id: &str,
    question: &str,
) -> Result<Appeal, Failure> {
    enter(db, member).await?;
    let question = question.trim();
    if question.is_empty() {
        let why = "api.appeal_question_missing";
        return Err(refused(StatusCode::BAD_REQUEST, why));
    }
    let by = Person::from(member);
    more_info::ask(db, &member.guild_id, appeal_id, question, &by).await
}

#[derive(Deserialize)]
pub struct ItemInPath {
    appeal_id: String,
    item_id: String,
}

/// `POST /appeals/{appeal_id}/items/{item_id}`
pub async fn send_item(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ItemInPath { appeal_id, item_id }): Path<ItemInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let place = (appeal_id.as_str(), item_id.as_str());
    let note = sent.get("note").and_then(Value::as_str);
    let judged = judge_item(&engine.db, &member, place, text(sent.get("outcome")), note).await?;
    let item = json!({
        "id": judged.id,
        "sanctionId": judged.sanction_id,
        "sanctionType": judged.sanction_type.db_value(),
        "sanctionReason": judged.sanction_reason,
        "sanctionCreatedAt": iso_date(&judged.sanction_created_at),
        "moderatorTag": judged.moderator_tag,
        "moderatorUserId": judged.moderator_user_id,
        "memberStatement": judged.member_statement,
        "outcome": judged.outcome.db_value(),
        "outcomeNote": judged.outcome_note,
    });
    Ok(Json(json!({ "item": item })).into_response())
}

/// `POST /appeals/{appeal_id}/decide`
pub async fn send_decision(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(AppealInPath { appeal_id }): Path<AppealInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let outcomes: Vec<(&str, &str)> = sent
        .get("outcomes")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(item, outcome)| (item.as_str(), outcome.as_str().unwrap_or_default()))
        .collect();
    let (decision, reason) = (text(sent.get("decision")), text(sent.get("reason")));
    let db = &engine.db;
    let decided = decide(db, &member, &appeal_id, decision, Some(reason), &outcomes).await?;
    Ok(Json(json!({ "appeal": ShownAppeal::of(&decided) })).into_response())
}

/// `POST /appeals/{appeal_id}/request-info`
pub async fn send_question(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(AppealInPath { appeal_id }): Path<AppealInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let question = text(sent.get("question"));
    let asked = ask_more(&engine.db, &member, &appeal_id, question).await?;
    Ok(Json(json!({ "appeal": ShownAppeal::of(&asked) })).into_response())
}
