//! The first message a newcomer reads: a tone to start from, and what it gives.
use runique::prelude::*;

use crate::{
    quick_setup::greeting_to_offer, screen_frame::Frame, server_content::server_name,
    server_language::ServerLanguage,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use tools::writing::{
    kept_texts::kept_texts,
    translated_texts::{Texts, text},
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/greeting.html";

/// The key, the label and the icon of each; what it says is `bot_greet_<key>`.
const TONES: [(&str, &str, &str); 3] = [
    ("warm", "obx_gr_warm", "heart"),
    ("plain", "obx_gr_plain", "align-left"),
    ("playful", "obx_gr_playful", "star"),
];

const TEXTS: &[&str] = &[
    "common_reason_fill_field",
    "common_save",
    "obx_gr_label",
    "obx_gr_lead",
    "obx_gr_server_hint",
    "obx_gr_title",
    "obx_gr_user_hint",
    "obx_saving",
    "onb_info_greeting_channel",
];

#[derive(Serialize)]
struct GreetingScreen {
    frame: Frame,
    tones: Vec<Tone>,
    message: String,
    placeholder: String,
    /// What the preview writes for `{user}` and `{server}`.
    newcomer: String,
    server: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Tone {
    label: String,
    icon: &'static str,
    message: String,
}

pub async fn show_greeting(visit: Visit) -> Result<Response, Failure> {
    let language = ServerLanguage::of(&visit).await;
    let (offered, server) = tokio::join!(
        greeting_to_offer(&visit, language),
        server_name(visit.guild_id()),
    );
    let screen = GreetingScreen {
        frame: Frame::of("greeting"),
        tones: TONES
            .into_iter()
            .map(|(key, label, icon)| Tone {
                label: text(label),
                icon,
                message: language.text(&format!("bot_greet_{key}")),
            })
            .collect(),
        message: offered.unwrap_or_else(|_| language.text("bot_greet_default")),
        placeholder: language.text("bot_greet_placeholder"),
        newcomer: visit.member.session.username.clone(),
        server: server.unwrap_or_else(|| text("obx_rc_your_server")),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}
