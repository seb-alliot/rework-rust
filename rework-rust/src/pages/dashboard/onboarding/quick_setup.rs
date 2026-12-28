//! The greeting the setup starts from: the express one saves it as it is, the step
//! `greeting` has the member change it.
use runique::{prelude::serde_json::Value, translation::Lang};

use crate::server_language::ServerLanguage;
use base_bot::relay::Refusal;
use dashboard_frame::visit::member_visit::Visit;
use guild_core::language::AVAILABLE;
use guild_welcome::messages;
use tools::answers::route_answers::read_answer_or_why;

/// The one a server has before anyone writes its own (`guild/welcome/messages.rs`).
const UNTOUCHED: &str = "bot.x6_welcome_default_welcome";

/// The server's own, else ours in its language.
pub async fn greeting_to_offer(visit: &Visit, language: ServerLanguage) -> Result<String, Refusal> {
    let read = messages::read(visit.engine(), visit.member.clone());
    let answer = read_answer_or_why::<Value>(read).await?;
    let written = answer["config"]["welcomeMessage"].as_str();
    let own = written.filter(|message| !message.is_empty() && !is_untouched(message));
    Ok(own.map_or_else(|| language.text("bot_greet_default_server"), str::to_owned))
}

fn is_untouched(message: &str) -> bool {
    AVAILABLE
        .into_iter()
        .any(|language| Lang::from(language).get(UNTOUCHED) == message)
}
