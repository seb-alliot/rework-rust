//! `/dashboard/{guild_id}/posters`, as `Posters.svelte`: the events of a month in an
//! image, with the tool of the planning on a page of its own. `poster.js` draws it.
mod routes;

pub use routes::routes;

use runique::prelude::*;

use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::{member_visit::Visit, server_clock::clock_of},
};
use tools::{
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

const TEMPLATE: &str = "pages/dashboard/studio/posters.html";
const PATH: &str = "/posters";
const MODULE: &str = "absences";
const GIVEAWAYS: &str = "giveaways";

const TEXTS: &[&str] = &[
    "common_delete",
    "common_edit",
    "common_none",
    "event_poster_background",
    "event_poster_banner",
    "event_poster_css",
    "event_poster_css_hint",
    "event_poster_default_title",
    "event_poster_desc",
    "event_poster_download",
    "event_poster_error",
    "event_poster_field_title",
    "event_poster_file",
    "event_poster_giveaways",
    "event_poster_next",
    "event_poster_not_remembered",
    "event_poster_prev",
    "event_poster_preview",
    "event_poster_title",
    "mp_module_off_title",
    "nav_modules",
    "planning_load_error",
    "ste_cfg_image_choose",
    "studio_preview",
];

/// As the component `plan_poster_tool` takes it.
#[derive(Serialize)]
struct Poster {
    /// `2026-12`
    month: String,
    reads: String,
    has_giveaways: bool,
}

#[derive(Serialize)]
struct PostersPage {
    is_off: bool,
    modules: String,
    poster: Poster,
    zone: &'static str,
    text: &'static Texts,
}

pub async fn posters(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (shell, clock) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        clock_of(&engine, &visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let clock = clock?;
    let id = visit.guild_id();
    let page = PostersPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        poster: Poster {
            month: clock.today().format("%Y-%m").to_string(),
            reads: format!("/api/dashboard/guilds/{id}/absences/planning-extras"),
            has_giveaways: visit.member.access.can_manage_settings() || state.may_view(GIVEAWAYS),
        },
        zone: clock.zone.name(),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "posters", &page).await)
}
