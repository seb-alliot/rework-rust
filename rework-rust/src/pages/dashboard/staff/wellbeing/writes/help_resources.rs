//! What the cell hands to who needs help.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::here;
use crate::{PART, saved::Resource, setup::resources::Help, texts};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, from_bot, sent_form_and_values},
    visit::member_visit::{OwnVisit, render_page},
};
use guild_core::access::Own;
use guild_wellbeing::{
    self as wellbeing,
    formulaires::{HelpPanel, HelpResources},
};
use tools::{
    answers::route_answers::read_answer_or_why,
    forms::htmx_forms::{is_from_htmx, leaving_for, refused, with_failure_message},
    writing::translated_texts::{Texts, text, texts as translated},
};

const RESOURCES: &str = "pages/dashboard/staff/_wellbeing_resources.html";

/// What `RESOURCES` shows.
#[derive(Serialize)]
struct ResourcesPart<'a> {
    help: Help<'a>,
    here: String,
    text: Texts,
}

/// `POST /wellbeing/resources/save`: the list as it was kept, trimmed and without the
/// nameless ones.
pub async fn save_resources(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    #[derive(Deserialize)]
    struct Kept {
        resources: Vec<Resource>,
    }
    let kept = async {
        let (_, body) = sent_form_and_values::<HelpResources>(&request).await?;
        let sent = read_answer_or_why::<Kept>(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            let body = JsonBody(Value::Object(body));
            wellbeing::setup::help::write_resources(engine, member, body).await
        });
        sent.await.map_err(from_bot)
    };
    let kept = match kept.await {
        Ok(kept) => kept,
        Err(failure) => return Ok(refused(&request, failure, &here(&visit)).await),
    };
    let part = ResourcesPart {
        help: Help::of(&kept.resources),
        here: here(&visit),
        text: translated(texts::TEXTS),
    };
    let part = render_page(request, RESOURCES, None, PART, &part);
    Ok(with_failure_message(
        part,
        &text("toast_wb_resources_saved"),
    ))
}

/// `POST /wellbeing/panel`: the message goes in the channel.
pub async fn post_panel(OwnVisit(visit): OwnVisit, request: Page) -> Response {
    let sent = async {
        let (_, body) = sent_form_and_values::<HelpPanel>(&request).await?;
        answer_of_write(async {
            let (engine, member) = (visit.engine(), Own(visit.member.clone()));
            wellbeing::setup::report_panel::publish(engine, member, JsonBody(Value::Object(body)))
                .await
        })
        .await
    };
    match sent.await {
        Ok(_) if is_from_htmx(&request.headers) => with_failure_message(
            StatusCode::NO_CONTENT.into_response(),
            &text("toast_wb_panel_posted"),
        ),
        Ok(_) => leaving_for(&request, &here(&visit)),
        Err(failure) => refused(&request, failure, &here(&visit)).await,
    }
}
