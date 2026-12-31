//! The points lost with time, and those given by hand.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{tab::show_page_again, told};
use crate::{Asked, Tab};
use base_web::{
    request::{InAddress, JsonBody},
    response::Failure,
};
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_core::access::Own;
use guild_prestige::{formulaires::MemberPoints, inactivity_decay, member_points};
use tools::{
    answers::route_answers::{path_with, read_answer, read_answer_or_why},
    forms::htmx_forms::{refused, why_refused},
    writing::translated_texts::{text, text_with},
};

const DECAY: &str = "pages/dashboard/leveling/_prestige_decay_preview.html";

/// `inactivity_decay::read`, as this page reads it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Decay {
    affected: i64,
    rp_lost: i64,
}

/// `GET /prestige/echelle/decay-preview`: what the next pass would take.
pub async fn preview_decay(visit: Visit, request: Page) -> Result<Response, Failure> {
    let decay = read_answer::<Decay>(async {
        inactivity_decay::read(visit.engine(), Own(visit.member.clone())).await
    })
    .await;
    let Some(decay) = decay else {
        let failure = Failure::refused(StatusCode::BAD_GATEWAY, &text("prg_load_error"));
        let here = Tab::Ladder.address(visit.guild_id());
        return Ok(refused(&request, failure, &here).await);
    };
    let said = text_with(
        "prg_decay_preview",
        &[
            ("affected", &decay.affected.to_string()),
            ("rpLost", &decay.rp_lost.to_string()),
        ],
    );
    Ok(render_page(request, DECAY, None, "said", &said))
}

/// `POST /prestige/classement/{user_id}/adjust`: gives points to a member, or
/// takes some. What is asked of the ranking stays in the address.
pub async fn adjust_points(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let here = Tab::Leaderboard.address(visit.guild_id());
    let member = request.part("user_id").to_string();
    let form = request.form::<MemberPoints>(MemberPoints::NAME);
    let form = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &here).await),
    };
    let mut body = json!({ "delta": form.delta() });
    if !form.reason().is_empty() {
        body["reason"] = json!(form.reason());
    }
    let adjusted = read_answer_or_why::<Value>(async {
        let (engine, own) = (visit.engine(), Own(visit.member.clone()));
        let path = path_with("user_id", &member)?;
        member_points::adjust(engine, own, path, JsonBody(body)).await
    })
    .await;
    if let Err(refusal) = adjusted {
        return Ok(refused(&request, told(refusal), &here).await);
    }
    let said = text("prg_member_adjusted");
    show_page_again(
        &engine,
        &visit,
        request,
        Tab::Leaderboard,
        &asked,
        Some(said),
    )
    .await
}
