//! `/dashboard/{guild_id}/partnerships` and `…/daily-algo`: features retired in
//! Kotbo v10.0. An old link or a bookmark says what happened to them.
use runique::prelude::*;

use crate::dashboard::{
    layout::page_frame,
    shared::{
        page::{member_visit::Visit, page_links::link_to},
        writing::translated_texts::{text, text_with},
    },
};
use base::common::web::response::Failure;

const TEMPLATE: &str = "pages/dashboard/general/retired_feature.html";

/// What `pages/dashboard/general/retired_feature.html` shows.
#[derive(Serialize)]
struct RetiredPage {
    title: String,
    description: String,
    home: String,
    back: String,
}

pub async fn partnerships(engine: Extension<AEngine>, visit: Visit) -> Result<Response, Failure> {
    show("/partnerships", "retired_partnerships", engine, visit).await
}

pub async fn daily_algo(engine: Extension<AEngine>, visit: Visit) -> Result<Response, Failure> {
    show("/daily-algo", "retired_daily_algo", engine, visit).await
}

/// `feature`: the name of its text.
async fn show(
    path: &str,
    feature: &str,
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Some((shell, _)) = page_frame::load(&engine, &visit.member, path).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let page = RetiredPage {
        title: text_with("retired_title", &[("feature", &text(feature))]),
        description: text("retired_desc"),
        home: link_to(visit.guild_id(), "/"),
        back: text("nf_back_home"),
    };
    Ok(visit.show(TEMPLATE, &shell, "retired", &page).await)
}
