//! The setup of a server, one screen per question, without the dashboard's menu.
//! The page draws what is around the screens; `?screen=` answers one of them alone,
//! asked by `js/pages/dashboard/onboarding/screens.js`. Nothing leads here yet: the
//! address is the final one once every step is written.
mod preview_text;
mod quick_setup;
mod routes;
mod screen_frame;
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
    quick_setup::QuickSetup,
    step_list::{PhaseLine, StepLine},
    theme_list::ThemeSections,
    track_list::TrackChoice,
};
use base::common::web::response::Failure;
use guild_onboarding as saved_setup;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::read_answer,
        page::{
            member_visit::Visit,
            page_links::{home_of, link_to},
        },
        writing::translated_texts::{Texts, texts},
    },
};
pub use writes::{finish_later, save_language, save_timezone, take_over};

const TEMPLATE: &str = "pages/dashboard/onboarding/onboarding.html";
const PATH: &str = "/onboarding";
/// Where the page is until every step is written: what its forms are sent under.
const ADDRESS: &str = "/onboarding/preview";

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
    "onb_moderation_unknown_level",
];

/// What `pages/dashboard/onboarding/onboarding.html` shows.
#[derive(Serialize)]
struct SetupPage {
    address: String,
    setup: Setup,
    styles: Vec<String>,
    scripts: Vec<String>,
    text: Texts,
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
    quick_setup: QuickSetup,
    said: Texts,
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
        address: link_to(id, ADDRESS),
        setup: Setup {
            guild_id: id.to_owned(),
            api: format!("/api/dashboard/guilds/{id}"),
            home: home_of(id),
            saved: saved.and_then(|saved| saved.state),
            steps: step_list::lines(),
            phases: step_list::phases(),
            tracks: track_list::choices(),
            themes: theme_list::SECTIONS,
            quick_setup: QuickSetup::offered(),
            said: texts(SAID),
        },
        styles: steps::files(".css"),
        scripts: steps::files(".js"),
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "onboarding", &page).await)
}
