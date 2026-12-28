//! What the bot publishes for the staff: the panel of the tickets, which the structure
//! posts, and the rules.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::told;
use crate::{
    presets::{
        articles::emoji_of,
        ticket_reasons::{kept_types, types_with},
    },
    server_language::ServerLanguage,
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::written_by,
    visit::member_visit::{OwnVisit, Visit},
};
use forms_server_settings::{ChosenRules, TicketReasons};
use guild_core::access::Own;
use guild_moderation::regulation::article_changes;
use guild_tickets::setup::{change_settings, settings};
use tools::{
    answers::route_answers::read_answer_or_why,
    forms::htmx_forms::{accepted, saying_for_information},
    writing::translated_texts::text,
};

/// `POST …/tickets`: the reasons picked, after those the server has. All its settings
/// are sent back: the route resets those that it isn't given.
pub async fn save_tickets(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<TicketReasons>(&request, TicketReasons::NAME).await?;
    let read = settings::read(visit.engine(), visit.member.clone());
    let (language, config) = tokio::join!(
        ServerLanguage::of(&visit),
        read_answer_or_why::<Map<String, Value>>(read),
    );
    let mut config = Value::Object(config.map_err(told)?);
    let types = types_with(kept_types(&config), &form.picked(), language);
    config["ticketEmbedColor"] = json!(form.colour());
    config["ticketTypes"] = json!(types);
    let member = Own(visit.member.clone());
    written_by(change_settings::change(
        visit.engine(),
        member,
        JsonBody(config),
    ))
    .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `POST …/rules`: the articles kept are added, then the bot publishes them all. Without
/// a channel for them they wait for their page: nothing is lost.
pub async fn publish_rules(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = accepted::<ChosenRules>(&request, ChosenRules::NAME).await?;
    let kept: Vec<Value> = form
        .kept()
        .iter()
        .map(|rule| {
            json!({
                "title": rule.title,
                "description": rule.description,
                "emoji": emoji_of(rule.name),
                "enabled": true,
            })
        })
        .collect();
    article_changes::add_all(&engine, &visit.member, &kept).await?;
    let published = visit
        .send_to_bot(Method::POST, "/regulation/publish", &json!({}))
        .await;
    let done = StatusCode::NO_CONTENT.into_response();
    Ok(match published {
        Ok(_) => done,
        Err(refusal) => {
            tracing::info!(status = %refusal.status, "règlement enregistré mais pas publié");
            saying_for_information(done, &text("onb_rules_saved_publish_later"))
        }
    })
}
