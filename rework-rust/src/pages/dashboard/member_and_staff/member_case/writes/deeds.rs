//! What the staff does about a member.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    answer,
    opened_case::{Place, Said, unknown},
};
use crate::member_case::Tab;
use base::common::web::{request::JsonBody, response::Failure};
use guild_core::access::Own;
use guild_members::{
    double_accounts,
    formulaires::{LinkedAccount, MemberAction, ModeratorNote},
    member_file::moderator_note,
};
use guild_moderation::written_reports::report_changes;
use guild_reputation::formulaires::PointsAdjustment;
use page_sanctions as sanctions;
use pages_core::dashboard::{
    moderation::answers::from_bot,
    shared::{
        answers::route_answers::{path_of, path_with, read_answer_or_why},
        forms::htmx_forms::{check_action, why_refused},
        page::member_visit::{OwnVisit, Visit},
        writing::translated_texts::{text, text_with},
    },
};

/// `POST /members/{user_id}/case/actions`
pub async fn moderate(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let form = request.form::<MemberAction>(MemberAction::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Err(form) => Err(why_refused(form.forms())),
        Ok(form) => {
            let form = form.into_form();
            let kind = form.kind();
            let path = format!("/members/{}/actions", place.id);
            let done = visit.send_to_bot(Method::POST, &path, &form.body()).await;
            done.map_err(from_bot).map(|answer| {
                let named = [("action", kind.as_str())];
                // Done on Discord, but not kept in their record.
                if answer["recordFailed"].as_bool().unwrap_or_default() {
                    Said::Partly(text_with("mcm_action_record_failed", &named))
                } else {
                    Said::Done(text_with("mcm_action_done", &named))
                }
            })
        }
    };
    answer(&engine, &visit, request, place, written).await
}

/// `POST /members/{user_id}/case/verification`: asks them to prove who they are.
pub async fn ask_verification(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let path = format!("/members/{}/actions", place.id);
    let body = json!({ "type": "REQUEST_VERIFICATION", "reason": text("mcm_verif_reason") });
    let written = ask_bot(&visit, &request, &path, &body).await;
    let said = written.map(|()| Said::Done(text("mcm_verif_sent")));
    answer(&engine, &visit, request, place, said).await
}

/// `POST /members/{user_id}/case/reputation/reset`
pub async fn reset_reputation(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let body = json!({ "scope": "member", "userId": place.id });
    let written = ask_bot(&visit, &request, "/reputation/reset", &body).await;
    answer(
        &engine,
        &visit,
        request,
        place,
        written.map(|()| Said::Nothing),
    )
    .await
}

/// `POST /members/{user_id}/case/reputation/adjust`: points given to them, or taken.
pub async fn adjust_reputation(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let form = request.form::<PointsAdjustment>(PointsAdjustment::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Err(form) => Err(why_refused(form.forms())),
        Ok(form) => {
            let body = form.into_form().body_for(&place.id);
            let path = "/reputation/adjustments";
            let answer = visit.send_to_bot(Method::POST, path, &body).await;
            answer
                .map(|_| Said::Done(text("api_ok_adjust_reputation")))
                .map_err(from_bot)
        }
    };
    answer(&engine, &visit, request, place, written).await
}

async fn ask_bot(visit: &Visit, request: &Page, path: &str, body: &Value) -> Result<(), Failure> {
    check_action(request).await?;
    let answer = visit.send_to_bot(Method::POST, path, body).await;
    answer.map(|_| ()).map_err(from_bot)
}

/// `POST /members/{user_id}/case/note`: what the moderators know of them.
pub async fn write_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let form = request.form::<ModeratorNote>(ModeratorNote::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Err(form) => Err(why_refused(form.forms())),
        Ok(form) => {
            let body = json!({ "note": form.into_form().note() });
            read_answer_or_why::<Value>(async {
                let member = Own(visit.member.clone());
                let of = path_with("user_id", &place.id)?;
                moderator_note::write(visit.engine(), member, of, JsonBody(body)).await
            })
            .await
            .map(|_| Said::Nothing)
            .map_err(from_bot)
        }
    };
    answer(&engine, &visit, request, place, written).await
}

/// `POST /members/{user_id}/case/linked-accounts`, for the administrators.
pub async fn link_account(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let mut form = request.form::<LinkedAccount>(LinkedAccount::NAME);
    form.of_member(&place.id);
    let written = match ValidationForm::try_form(form, &request).await {
        Err(form) => Err(why_refused(form.forms())),
        Ok(form) => {
            let (other, reason) = form.into_form().sent_to(&place.id);
            let body = json!({ "targetAccountId": other, "reason": reason });
            read_answer_or_why::<Value>(async {
                let of = path_with("user_id", &place.id)?;
                let member = visit.member.clone();
                double_accounts::link_member(visit.engine(), member, of, JsonBody(body)).await
            })
            .await
            .map(|_| Said::Done(text("mcm_link_success")))
            .map_err(from_bot)
        }
    };
    answer(&engine, &visit, request, place, written).await
}

/// `POST /members/{user_id}/case/linked-accounts/{account_id}/remove`, for the
/// administrators.
pub async fn unlink_account(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let account = request.get_path("account_id").unwrap_or_default();
    let written = match check_action(&request).await {
        Err(why) => Err(why),
        Ok(()) => read_answer_or_why::<Value>(async {
            let pair = path_of(json!({ "user_id": place.id, "target_id": account }))?;
            double_accounts::unlink_member(visit.engine(), visit.member.clone(), pair).await
        })
        .await
        .map(|_| Said::Nothing)
        .map_err(from_bot),
    };
    answer(&engine, &visit, request, place, written).await
}

/// `POST /members/{user_id}/case/sanctions/reports/{report_id}`: the report then
/// shows as it is read.
pub async fn change_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    report_changes::check(&engine.db, &visit.member).await?;
    let Some(mut place) = Place::of(&visit, &request) else {
        return Ok(unknown());
    };
    let changed = sanctions::change_report(&engine, &visit, &request).await;
    if let Ok(Some(sanction)) = &changed {
        place.tab = Some(Tab::Sanctions.id().to_string());
        place.query = format!("sanction={}", urlencoding::encode(sanction));
    }
    let said = changed.map(|_| Said::Done(text("sc_report_updated")));
    answer(&engine, &visit, request, place, said).await
}
