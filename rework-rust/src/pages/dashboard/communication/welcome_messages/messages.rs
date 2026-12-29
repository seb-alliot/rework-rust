//! What the bot says when a member arrives, leaves or boosts the server: one
//! form each, with the message as Discord will show it.
use runique::prelude::{serde_json::Value, *};

use super::{EXAMPLE, answer::Messages, appearance::Look};
use forms_welcome_messages::{ArrivalMessage, BoostMessage, DepartureMessage};
use tools::{
    forms::form_choices::{Choice, with_missing_choices},
    writing::translated_texts::{text, text_with},
};

/// What `components/welcome/message.html` shows.
#[derive(Serialize)]
pub struct MessageForm {
    /// The name of the form, and the end of the address it is sent to.
    name: &'static str,
    saved_at: &'static str,
    icon: &'static str,
    title: String,
    /// The names of its fields, as the bot reads them.
    switch: &'static str,
    channel: &'static str,
    message: &'static str,
    is_on: bool,
    channel_id: String,
    channels: Vec<Choice>,
    written: String,
    message_label: String,
    placeholder: String,
    presets: Vec<Preset>,
    /// How the message of arrival looks, and the words only it may hold.
    look: Option<Look>,
    more_words: Option<[String; 2]>,
    image: Image,
    /// When the example is said.
    time: &'static str,
    /// Said while it is off.
    off: String,
}

/// A message ready to pick.
#[derive(Serialize)]
struct Preset {
    label: String,
    icon: &'static str,
    text: String,
}

/// The card drawn under the message, and what its editor starts from.
#[derive(Serialize)]
struct Image {
    /// `welcome`, `leave` or `boost`.
    kind: &'static str,
    switch: &'static str,
    address: &'static str,
    is_on: bool,
    url: String,
    label: String,
    description: String,
    url_label: String,
    url_placeholder: &'static str,
    /// The field that holds the drawing, and it in JSON: empty for the usual card.
    design_field: &'static str,
    design: String,
    /// What the card says in the place of `{title}` and `{subtitle}`.
    title: String,
    subtitle: String,
    /// The words a text of the card may hold.
    variables: String,
}

/// What stands for the words of a card.
const CARD_WORDS: &str = "{title} {username} {subtitle} {server} {memberCount}";

fn card_subtitle() -> String {
    text_with(
        "announcements_preview_welcome_sub",
        &[
            ("count", EXAMPLE.member_count),
            ("server", EXAMPLE.server_on_card),
        ],
    )
}

fn card_variables() -> String {
    text_with("wce_variables", &[("list", CARD_WORDS)])
}

fn design_text(design: Option<Value>) -> String {
    design.map(|design| design.to_string()).unwrap_or_default()
}

fn preset(label: &str, icon: &'static str, written: &str) -> Preset {
    Preset {
        label: text(label),
        icon,
        text: text(written),
    }
}

pub fn arrival_message(saved: Messages, channels: Vec<Choice>, look: Option<Look>) -> MessageForm {
    MessageForm {
        name: ArrivalMessage::NAME,
        saved_at: "arrival",
        icon: "door-open",
        title: text("announcements_welcome_title"),
        switch: "welcomeEnabled",
        channel: "welcomeChannelId",
        message: "welcomeMessage",
        is_on: saved.welcome_enabled,
        channels: with_missing_choices(channels, &[&saved.welcome_channel_id], "#"),
        channel_id: saved.welcome_channel_id.unwrap_or_default(),
        written: saved.welcome_message.unwrap_or_default(),
        message_label: text("announcements_message_content"),
        placeholder: text("announcements_welcome_placeholder"),
        presets: vec![
            preset(
                "e2_preset_welcome_classic",
                "door-open",
                "e2_preset_welcome_classic_text",
            ),
            preset(
                "e2_preset_welcome_festive",
                "sparkles",
                "e2_preset_welcome_festive_text",
            ),
            preset(
                "e2_preset_welcome_immersive",
                "shield",
                "e2_preset_welcome_immersive_text",
            ),
            preset(
                "e2_preset_welcome_warm",
                "users",
                "e2_preset_welcome_warm_text",
            ),
            preset(
                "e2_preset_welcome_gaming",
                "gamepad-2",
                "e2_preset_welcome_gaming_text",
            ),
        ],
        look,
        more_words: Some([
            text_with("wa_created_var", &[("name", "{user.created}")]),
            text_with("wa_human_var", &[("name", "{server.human_count}")]),
        ]),
        image: Image {
            kind: "welcome",
            switch: "welcomeImageEnabled",
            address: "welcomeImageUrl",
            is_on: saved.welcome_image_enabled,
            url: saved.welcome_image_url.unwrap_or_default(),
            label: text("announcements_welcome_image_enable"),
            description: text("announcements_welcome_image_desc"),
            url_label: text("announcements_welcome_image_url_label"),
            url_placeholder: "https://example.com/background.png",
            design_field: "welcomeCardDesign",
            design: design_text(saved.welcome_card_design),
            title: text("announcements_preview_welcome_title"),
            subtitle: card_subtitle(),
            variables: card_variables(),
        },
        time: "12:00",
        off: text("announcements_welcome_disabled"),
    }
}

pub fn departure(saved: Messages, channels: Vec<Choice>) -> MessageForm {
    MessageForm {
        name: DepartureMessage::NAME,
        saved_at: "leave",
        icon: "log-out",
        title: text("announcements_leave_title"),
        switch: "leaveEnabled",
        channel: "leaveChannelId",
        message: "leaveMessage",
        is_on: saved.leave_enabled,
        channels: with_missing_choices(channels, &[&saved.leave_channel_id], "#"),
        channel_id: saved.leave_channel_id.unwrap_or_default(),
        written: saved.leave_message.unwrap_or_default(),
        message_label: text("announcements_message_content"),
        placeholder: text("announcements_leave_placeholder"),
        presets: vec![
            preset(
                "e2_preset_leave_simple",
                "log-out",
                "e2_preset_leave_simple_text",
            ),
            preset("e2_preset_leave_sad", "frown", "e2_preset_leave_sad_text"),
            preset(
                "e2_preset_leave_neutral",
                "smile",
                "e2_preset_leave_neutral_text",
            ),
            preset(
                "e2_preset_leave_poetic",
                "cloud",
                "e2_preset_leave_poetic_text",
            ),
            preset(
                "e2_preset_leave_dramatic",
                "play",
                "e2_preset_leave_dramatic_text",
            ),
        ],
        look: None,
        more_words: None,
        image: Image {
            kind: "leave",
            switch: "leaveImageEnabled",
            address: "leaveImageUrl",
            is_on: saved.leave_image_enabled,
            url: saved.leave_image_url.unwrap_or_default(),
            label: text("wce_leave_image_enable"),
            description: text("wce_leave_image_desc"),
            url_label: text("wce_leave_image_url_label"),
            url_placeholder: "https://example.com/background.png",
            design_field: "leaveCardDesign",
            design: design_text(saved.leave_card_design),
            title: text("wce_preview_leave_title"),
            subtitle: card_subtitle(),
            variables: card_variables(),
        },
        time: "12:05",
        off: text("announcements_leave_disabled"),
    }
}

pub fn boost(saved: Messages, channels: Vec<Choice>) -> MessageForm {
    MessageForm {
        name: BoostMessage::NAME,
        saved_at: "boost",
        icon: "zap",
        title: text("announcements_boost_title"),
        switch: "boostEnabled",
        channel: "boostChannelId",
        message: "boostMessage",
        is_on: saved.boost_enabled,
        channels: with_missing_choices(channels, &[&saved.boost_channel_id], "#"),
        channel_id: saved.boost_channel_id.unwrap_or_default(),
        written: saved.boost_message.unwrap_or_default(),
        message_label: text("announcements_boost_content_label"),
        placeholder: text("announcements_boost_placeholder"),
        presets: vec![
            preset(
                "e2_preset_boost_standard",
                "zap",
                "e2_preset_boost_standard_text",
            ),
            preset(
                "e2_preset_boost_premium",
                "gem",
                "e2_preset_boost_premium_text",
            ),
            preset("e2_preset_boost_epic", "zap", "e2_preset_boost_epic_text"),
            preset(
                "e2_preset_boost_festive",
                "sparkles",
                "e2_preset_boost_festive_text",
            ),
            preset(
                "e2_preset_boost_heroic",
                "trophy",
                "e2_preset_boost_heroic_text",
            ),
        ],
        look: None,
        more_words: None,
        image: Image {
            kind: "boost",
            switch: "boostImageEnabled",
            address: "boostImageUrl",
            is_on: saved.boost_image_enabled,
            url: saved.boost_image_url.unwrap_or_default(),
            label: text("announcements_boost_image_enable"),
            description: text("announcements_boost_image_desc"),
            url_label: text("announcements_boost_image_url_label"),
            url_placeholder: "https://example.com/boost-background.png",
            design_field: "boostCardDesign",
            design: design_text(saved.boost_card_design),
            title: text("announcements_preview_boost_title"),
            subtitle: card_subtitle(),
            variables: card_variables(),
        },
        time: "12:10",
        off: text("announcements_boost_disabled"),
    }
}
