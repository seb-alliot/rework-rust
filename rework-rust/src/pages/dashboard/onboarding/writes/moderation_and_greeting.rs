//! What a step and the express setup both write.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, json},
        *,
    },
};

use super::told;
use crate::{quick_setup::greeting_to_offer, server_language::ServerLanguage};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::OwnVisit;
use forms_server_settings::SetupGreeting;
use page_security_setup::write_level;
use tools::forms::htmx_forms::accepted;

/// `POST …/moderation`: the filters of the messages, then the protection against raids.
pub async fn save_moderation(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    write_level(&engine, &visit, &request).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `POST …/greeting`: the arrivals are greeted, with the message sent or, without any,
/// the one the setup offers.
pub async fn save_greeting(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = accepted::<SetupGreeting>(&request, SetupGreeting::NAME).await?;
    let message = match form.message() {
        Some(message) => message.to_owned(),
        None => {
            let language = ServerLanguage::of(&visit).await;
            greeting_to_offer(&visit, language).await.map_err(told)?
        }
    };
    let settings = [
        ("welcomeEnabled".to_string(), json!(true)),
        ("welcomeMessage".to_string(), json!(message)),
    ];
    guild_welcome::save_messages(&engine, &visit.member, Map::from_iter(settings)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
