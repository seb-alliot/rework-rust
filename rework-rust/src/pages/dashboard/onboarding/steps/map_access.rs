//! Which channel is what: each element of the server template is one the server has,
//! one to create, or nothing. `steps/map-access.js` draws the lines, from the template
//! the page read.
use runique::{prelude::*, translation::Lang};

use crate::{preview_text::example_pieces, screen_frame::Frame};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_core::language;
use tools::{
    answers::route_answers::read_answer,
    discord::discord_text::Piece,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/map-access.html";
const USUAL_LANGUAGE: &str = "fr";

/// The sections of the server template asked together, their title and their icon.
const SECTIONS: [(&str, &str, &str); 8] = [
    ("access security", "obm_access", "door-open"),
    ("staff", "obm_staff", "users"),
    ("tickets", "obm_support", "inbox"),
    ("welcome", "obm_welcome", "book-open"),
    ("stats", "obm_counters", "bar-chart-3"),
    ("text bots", "obm_chat", "message-circle"),
    ("fun", "obm_fun", "sparkles"),
    ("voice", "obm_voice", "mic"),
];

/// The elements that say what they are. Their texts are `onb_line_…`.
const EXPLAINED: [&str; 22] = [
    "role.member",
    "security.honeypot",
    "role.staff",
    "staff.general",
    "staff.log",
    "tickets.panel",
    "tickets.logs",
    "welcome.welcome",
    "welcome.rules",
    "stats.members",
    "stats.online",
    "text.general",
    "text.media",
    "text.random",
    "fun.memes",
    "fun.games",
    "fun.music",
    "fun.starboard",
    "bots.rpg",
    "bots.level",
    "voice.general",
    "voice.generator",
];

const TEXTS: &[&str] = &[
    "obx_mp_category",
    "obx_mp_empty_category",
    "obx_mp_locked",
    "obx_skip",
    "onb_map_accept",
    "onb_map_lead",
    "onb_map_title",
];

/// What `steps/map-access.js` says.
const SAID: &[&str] = &[
    "obx_mp_create",
    "obx_mp_dormant_many",
    "obx_mp_dormant_one",
    "obx_mp_in",
    "obx_mp_in_chosen",
    "obx_mp_in_new",
    "obx_mp_locked_line",
    "obx_mp_root",
    "obx_mp_skip",
    "obx_mp_suggested",
    "obx_mp_will_create",
    "onb_info_aria",
    "onb_map_tally",
];

#[derive(Serialize)]
struct MappingScreen {
    frame: Frame,
    sections: Vec<Section>,
    explained: Vec<Explained>,
    /// Where the examples that aren't of a text channel are shown, as the server names it.
    usual_channel: String,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Section {
    keys: &'static str,
    title: String,
    icon: &'static str,
}

/// What is behind the “i” of a line.
#[derive(Serialize)]
struct Explained {
    key: &'static str,
    icon: &'static str,
    description: String,
    example: Vec<Piece>,
}

#[derive(Deserialize)]
struct ServerLanguage {
    locale: String,
}

pub async fn show_map_access(visit: Visit) -> Result<Response, Failure> {
    let language =
        read_answer::<ServerLanguage>(language::read(visit.engine(), visit.member.clone()))
            .await
            .map_or_else(|| USUAL_LANGUAGE.to_owned(), |read| read.locale);
    let screen = MappingScreen {
        frame: Frame::of("map-access"),
        sections: SECTIONS
            .into_iter()
            .map(|(keys, title, icon)| Section {
                keys,
                title: text(title),
                icon,
            })
            .collect(),
        explained: EXPLAINED.into_iter().map(Explained::of).collect(),
        usual_channel: Lang::from(language.as_str())
            .get("dashboard.bot_ch_general")
            .into_owned(),
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

impl Explained {
    fn of(key: &'static str) -> Self {
        let name = key.replace('.', "_");
        let icon = match key.split('.').next() {
            Some("role") => "shield",
            Some("stats" | "voice") => "mic",
            _ => "message-circle",
        };
        Self {
            key,
            icon,
            description: text(&format!("onb_line_{name}_desc")),
            example: example_pieces(&text(&format!("onb_line_{name}_sample"))),
        }
    }
}
