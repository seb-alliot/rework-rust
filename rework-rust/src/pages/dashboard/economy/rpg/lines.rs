//! One more line of a list of the game: a material, a loot, a floor or a choice.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{
    Asked, PATH, Tab,
    page_content::{Addresses, may_manage, read_config},
    page_texts::TEXTS,
    tabs::Read,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use form_shared::page_form::free_line;
use guild_economy::formulaires::{
    CHOICES, FLOORS, LOOT, MATERIALS, MOST_CHOICES, MOST_FLOORS, MOST_LOOT, MOST_MATERIALS,
};
use tools::writing::{kept_texts::kept_texts, translated_texts::Texts};

const LINE: &str = "pages/dashboard/economy/_rpg_line.html";

/// What `pages/dashboard/economy/_rpg_line.html` shows.
#[derive(Serialize)]
struct Line {
    /// The name of its list.
    kind: &'static str,
    at: usize,
    /// The form it is added to, for what it picks from.
    form: Value,
    text: &'static Texts,
}

/// `GET /rpg/{what}/line`: `edit` or `new`, as the address of the form, and its fields.
pub async fn line(
    Extension(engine): Extension<AEngine>,
    Query(sent): Query<StrMap>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (tab, kind, most) = match request.get_path("what") {
        Some("recipes") => (Tab::Recipes, MATERIALS, MOST_MATERIALS),
        Some("monsters") => (Tab::Bestiary, LOOT, MOST_LOOT),
        Some("dungeons") => (Tab::Dungeons, FLOORS, MOST_FLOORS),
        Some("events") => (Tab::Adventures, CHOICES, MOST_CHOICES),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let (shell, config) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_config(&visit),
    );
    let Some((_, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !may_manage(&visit, &state) {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let Some(at) = free_line(&sent, "", kind, most) else {
        // Full: nothing is added.
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let Some(config) = config else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let asked = Asked {
        edit: sent.get("edit").cloned(),
        new: sent.get("new").cloned(),
        ..Asked::default()
    };
    let (zone, read) = tokio::join!(visit.timezone(&engine), Read::of(tab, &visit, &asked));
    let addresses = Addresses::of(visit.guild_id(), tab);
    let known = addresses.known(&visit, &config, &asked, &state, zone?);
    let Some(form) = read.form(&known) else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let line = Line {
        kind,
        at,
        form,
        text: kept_texts(TEXTS),
    };
    Ok(render_page(request, LINE, None, "line", &line))
}
