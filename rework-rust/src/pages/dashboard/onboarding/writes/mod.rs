//! What the setup writes with a form: the server's language and time, what another bot
//! left, what the bot lays out, and how it ends. The scripts send them (`sendForm`
//! of `server.js`) and open the next step: only the roles of the staff are drawn again.
mod going_live;
mod levels_and_economy;
mod logs_and_staff;
mod mcp_key;
mod moderation_and_greeting;
mod new_roles_and_channels;
mod quests_and_drops;
mod tickets_and_rules;

pub use going_live::{activate, finish, finish_later};
pub use levels_and_economy::{sell_item, set_up_economy, set_up_levels};
pub use logs_and_staff::{save_logs, save_staff};
pub use mcp_key::make_mcp_key;
pub use moderation_and_greeting::{save_greeting, save_moderation};
pub use new_roles_and_channels::{make_channel, make_staff_roles};
pub use quests_and_drops::{add_quest, set_up_drops};
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};
pub use tickets_and_rules::{publish_rules, save_tickets};

use base_bot::relay::Refusal;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::Visit;
use forms_bot_migration::TickedProposals;
use forms_server_settings::{BotLanguage, ServerLayout, TimeZone};
use guild_core::timezone;
use tools::{
    answers::{refusal_texts, route_answers::read_answer_or_why},
    forms::htmx_forms::{accepted, saying_partly, with_failure_message},
    writing::translated_texts::text_with,
};

/// `POST …/language`: the bot writes its published panels again in the new language.
pub async fn save_language(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<BotLanguage>(&request, BotLanguage::NAME).await?;
    let body = json!({ "language": form.cleaned::<String>("language") });
    let written = visit.send_to_bot(Method::PATCH, "/language", &body).await;
    written.map_err(told)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `POST …/timezone`.
pub async fn save_timezone(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<TimeZone>(&request, TimeZone::NAME).await?;
    let body = JsonBody(json!({ "timezone": form.cleaned::<String>("timezone") }));
    let written = timezone::save_timezone(visit.engine(), visit.member.clone(), body);
    let written = read_answer_or_why::<Value>(written).await;
    written.map_err(told)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `POST …/migration`: the bot, which found them, takes over what is kept. Answers how
/// many it did.
pub async fn take_over(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<TickedProposals>(&request, TickedProposals::NAME).await?;
    let body = json!({ "keys": form.keys() });
    let answer = visit
        .send_to_bot(Method::POST, "/migration/apply", &body)
        .await
        .map_err(told)?;
    let count = |name: &str| answer[name].as_array().map_or(0, Vec::len);
    let (applied, skipped) = (count("applied"), count("skipped"));
    let counted = Json(json!({ "applied": applied })).into_response();
    let (applied, skipped_too) = (applied.to_string(), skipped.to_string());
    Ok(if skipped > 0 {
        let numbers = [("applied", &*applied), ("skipped", &*skipped_too)];
        saying_partly(counted, &text_with("mig_applied_partial", &numbers))
    } else {
        let numbers = [("count", &*applied)];
        with_failure_message(counted, &text_with("onb_migration_applied", &numbers))
    })
}

/// `POST …/structure`: the bot lays out what was picked, and answers what it made.
pub async fn build_structure(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<ServerLayout>(&request, ServerLayout::NAME).await?;
    let built = visit
        .send_to_bot(Method::POST, "/server-template/apply", &form.sent())
        .await
        .map_err(told)?;
    Ok(Json(built).into_response())
}

fn told(refusal: Refusal) -> Failure {
    refusal_texts::refused_by_bot(refusal)
}
