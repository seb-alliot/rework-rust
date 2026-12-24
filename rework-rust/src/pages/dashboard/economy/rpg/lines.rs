//! One more line of a list of the game: a material, a loot, a floor or a choice.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, to_value},
        *,
    },
};

use super::{Asked, TEXTS, Tab, may_manage, open, read_config};
use crate::{
    common::response::Failure,
    formulaires::{
        economy::role_playing::{
            CHOICES, FLOORS, LOOT, MATERIALS, MOST_CHOICES, MOST_FLOORS, MOST_LOOT, MOST_MATERIALS,
        },
        shared::page_form::free_line,
    },
    pages::dashboard::{
        layout::page_frame,
        shared::{
            member_visit::{Visit, render_page},
            translated_texts::{Texts, texts},
        },
    },
};

const LINE: &str = "pages/dashboard/economy/_rpg_line.html";

/// What `pages/dashboard/economy/_rpg_line.html` shows.
#[derive(Serialize)]
struct Line {
    /// The name of its list.
    kind: &'static str,
    at: usize,
    /// The form it is added to, for what it picks from.
    form: Value,
    text: Texts,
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
        page_frame::load(&engine, &visit.member, super::PATH),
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
    let shown = open(&engine, &visit, tab, &asked, &config, &state).await?;
    let form = to_value(&shown)?["content"]["form"].take();
    if form.is_null() {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    }
    let line = Line {
        kind,
        at,
        form,
        text: texts(TEXTS),
    };
    Ok(render_page(request, LINE, None, "line", &line))
}
