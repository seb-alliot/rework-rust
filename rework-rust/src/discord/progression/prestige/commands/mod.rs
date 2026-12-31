//! `/prestige`, for the members, and `/prestige-admin`, for the staff.
pub mod member;
pub mod staff;

use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use discord_shared::{
    checks::failures::Failed, language::said, screens::panels::Panel, sending::calls::CommandCall,
};

/// Tells, only to who asked, why nothing is done.
async fn refuse(call: &CommandCall, reason: &str) -> Result<(), Failed> {
    let cross = Emojis::of_discord().await.draw(":error:");
    let refusal = format!("{cross} {}", said(call.lang, reason));
    call.answer_privately(&Message::text(refusal)).await
}

/// The panel both commands show `body` in.
fn panel(emojis: &Emojis, color: u32, title: String, body: String) -> Message {
    let panel = Panel {
        color,
        title,
        picture: None,
        parts: vec![Component::separator(true), Component::text(body)],
        footer: "Prestige".to_string(),
    };
    panel.drawn(emojis)
}
