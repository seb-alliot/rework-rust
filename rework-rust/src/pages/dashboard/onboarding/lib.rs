//! The setup of a server, one screen per question, without the dashboard's menu.
//! The page draws what is around the screens; `?screen=` answers one of them alone,
//! asked by `pages/dashboard/onboarding/screens.js`. Until it ends, every page of the
//! server leads here (`Visit` of the dashboard's frame); then it leads to the dashboard.
mod channel_picker;
mod level_choices;
mod presets;
mod preview_text;
mod quick_setup;
mod routes;
mod screen_frame;
mod server_content;
mod server_language;
mod step_list;
mod steps;
mod theme_list;
mod track_list;
mod writes;

pub use routes::routes;
use runique::{
    axum::extract::rejection::QueryRejection,
    prelude::{serde_json::Value, *},
};

use self::{
    step_list::{PhaseLine, StepLine},
    theme_list::ThemeSections,
    track_list::TrackChoice,
};
use base_web::response::Failure;
use dashboard_frame::{layout::page_frame, visit::member_visit::Visit};
use forms_protection_level::ProtectionLevel;
use forms_server_settings::{KeptLogs, SetupGreeting};
use guild_onboarding as saved_setup;
use tools::{
    answers::route_answers::read_answer,
    discord::emojis::Emojis,
    page::page_links::{home_of, link_to},
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};
pub use writes::{
    activate, add_quest, build_structure, finish, finish_later, make_channel, make_mcp_key,
    make_staff_roles, publish_rules, save_greeting, save_language, save_logs, save_moderation,
    save_staff, save_tickets, save_timezone, sell_item, set_up_drops, set_up_economy,
    set_up_levels, take_over,
};

const TEMPLATE: &str = "pages/dashboard/onboarding/onboarding.html";
const PATH: &str = "/onboarding";

const TEXTS: &[&str] = &[
    "common_loading",
    "common_retry",
    "obx_load_failed",
    "obx_wc_defer",
    "onb_defer_hint",
    "onb_migration_scanning",
    "onb_resume_dismiss",
    "onb_resume_question",
    "onb_resume_reason_question",
    "onb_resume_reason_time",
    "onb_resume_reason_unsure",
    "onb_resume_title",
    "onb_shell_sound_off",
    "onb_shell_sound_on",
    "onb_tracks_edit",
    "ppf_back_short",
    "sbx_switch_server",
];

/// What the scripts of every step may say.
const SAID: &[&str] = &[
    "common_retry",
    "obx_forbidden",
    "obx_load_failed",
    "obx_wc_defer_failed",
    "onb_greeting_save_failed",
    "onb_moderation_save_failed",
];

/// What `pages/dashboard/onboarding/onboarding.html` shows.
#[derive(Serialize)]
struct SetupPage {
    address: String,
    forms: BackgroundForms,
    setup: Setup,
    styles: Vec<String>,
    scripts: Vec<String>,
    /// Those a step picks one from.
    emojis: Emojis,
    text: &'static Texts,
}

/// The names of the forms sent once their step has left the page.
#[derive(Serialize)]
struct BackgroundForms {
    moderation: &'static str,
    greeting: &'static str,
    logs: &'static str,
}

/// What the scripts start from (`wizard.js`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Setup {
    guild_id: String,
    api: String,
    home: String,
    /// The answers as `wizard.js` last sent them, maybe from another device.
    saved: Option<Value>,
    steps: Vec<StepLine>,
    phases: Vec<PhaseLine>,
    tracks: Vec<TrackChoice>,
    themes: &'static [ThemeSections],
    said: &'static Texts,
}

#[derive(Deserialize)]
struct SavedSetup {
    state: Option<Value>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    screen: Option<String>,
}

pub async fn onboarding(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    if !visit.is_being_set_up() {
        return Ok(Redirect::to(&home_of(visit.guild_id())).into_response());
    }
    let Query(asked) = asked.unwrap_or_default();
    if let Some(screen) = asked.screen {
        return steps::show_step(&screen, &engine, visit).await;
    }
    let (shell, saved) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<SavedSetup>(saved_setup::read(visit.engine(), visit.member.clone())),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let page = SetupPage {
        address: link_to(id, PATH),
        forms: BackgroundForms {
            moderation: ProtectionLevel::NAME,
            greeting: SetupGreeting::NAME,
            logs: KeptLogs::NAME,
        },
        setup: Setup {
            guild_id: id.to_owned(),
            api: format!("/api/dashboard/guilds/{id}"),
            home: home_of(id),
            saved: saved.and_then(|saved| saved.state),
            steps: step_list::lines(),
            phases: step_list::phases(),
            tracks: track_list::choices(),
            themes: theme_list::SECTIONS,
            said: kept_texts(SAID),
        },
        styles: steps::files(".css"),
        scripts: steps::files(".js"),
        emojis: Emojis::of(id),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "onboarding", &page).await)
}
