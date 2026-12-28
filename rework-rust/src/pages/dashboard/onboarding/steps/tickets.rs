//! What the members write to the staff for, and the colour of the panels. Before the
//! structure, which publishes the panel of the tickets.
use runique::prelude::{serde_json::Value, *};

use crate::{
    PATH,
    presets::{
        panel_colors::{PanelColor, USUAL_COLOR, panel_colors},
        ticket_reasons::{TICKET_REASONS, kept_types},
    },
    screen_frame::Frame,
    server_language::ServerLanguage,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_server_settings::TicketReasons;
use guild_tickets::setup::settings;
use tools::{
    answers::route_answers::read_answer,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/tickets.html";
const USUAL_EMOJI: &str = "🎫";

const TEXTS: &[&str] = &[
    "common_save",
    "obx_saving",
    "obx_skip",
    "obx_tk_color",
    "obx_tk_color_desc",
    "obx_tk_inherited",
    "obx_tk_preview_title",
    "obx_tk_title",
    "onb_info_tickets_channel",
];

/// What `steps/tickets.js` says.
const SAID: &[&str] = &[
    "obx_tk_preview_desc",
    "obx_tk_preview_empty",
    "onb_tickets_save_failed",
];

#[derive(Serialize)]
struct TicketsScreen {
    address: String,
    form: &'static str,
    frame: Frame,
    lead: String,
    /// The reasons the server has already: they stay.
    kept: Vec<String>,
    reasons: Vec<ReasonCard>,
    /// The labels of the buttons of the panel: those kept, then those offered.
    buttons: Vec<String>,
    colors: Vec<PanelColor>,
    usual_color: &'static str,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ReasonCard {
    key: &'static str,
    emoji: &'static str,
    label: String,
    description: String,
    themes: &'static str,
    /// Among those kept: it adds nothing then.
    is_kept: bool,
}

pub async fn show_tickets(visit: Visit) -> Result<Response, Failure> {
    let (language, config) = tokio::join!(
        ServerLanguage::of(&visit),
        read_answer::<Value>(settings::read(visit.engine(), visit.member.clone())),
    );
    // Not read, they are kept as well: the write reads them again.
    let types = config.as_ref().map(kept_types).unwrap_or_default();
    let kept: Vec<String> = types.iter().map(button_of).collect();
    let reasons: Vec<ReasonCard> = TICKET_REASONS
        .iter()
        .map(|reason| ReasonCard {
            key: reason.key,
            emoji: reason.emoji,
            label: reason.label(language),
            description: reason.description(language),
            themes: reason.themes,
            is_kept: types.iter().any(|kind| kind["id"] == reason.key),
        })
        .collect();
    let offered = reasons
        .iter()
        .map(|reason| format!("{} {}", reason.emoji, reason.label));
    let screen = TicketsScreen {
        address: link_to(visit.guild_id(), PATH),
        form: TicketReasons::NAME,
        frame: Frame::of("tickets"),
        lead: if kept.is_empty() {
            text("obx_tk_lead")
        } else {
            let count = kept.len().to_string();
            text_with("obx_tk_lead_inherited", &[("count", &count)])
        },
        buttons: kept.iter().cloned().chain(offered).collect(),
        kept,
        reasons,
        colors: panel_colors(),
        usual_color: USUAL_COLOR,
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

fn button_of(kind: &Value) -> String {
    let emoji = kind["emoji"].as_str().unwrap_or(USUAL_EMOJI);
    let label = kind["label"].as_str().unwrap_or_default();
    format!("{emoji} {label}")
}
