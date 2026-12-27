//! `/dashboard/{guild_id}/banners`, as `Banners.svelte`: a model, a text and an image
//! behind it, to download or to put in a message. The server keeps nothing:
//! `banners.js` draws the image, and hands it over to the embed builder.
mod models;
mod routes;

pub use routes::routes;

use runique::prelude::*;

use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::Visit,
};
use models::{Model, SegmentedChoice, alignments, models, sizes};
use tools::{
    page::page_links::link_to,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

const TEMPLATE: &str = "pages/dashboard/studio/banners.html";
const PATH: &str = "/banners";
const MODULE: &str = "embed_builder";

const TEXTS: &[&str] = &[
    "banner_align",
    "banner_color_from",
    "banner_color_to",
    "banner_desc",
    "banner_download",
    "banner_format",
    "banner_label_subtitle",
    "banner_label_title",
    "banner_settings",
    "banner_shade",
    "banner_template",
    "banner_title",
    "banner_use_in_message",
    "common_cancel",
    "common_close",
    "fcp_eyedropper",
    "fcp_hex",
    "fcp_hue",
    "fcp_none",
    "fcp_pad",
    "fcp_presets",
    "fcp_preview",
    "fcp_title",
    "imgp_hint",
    "imgp_import",
    "imgp_link",
    "imgp_remove",
    "imgp_too_large",
    "imgp_unreadable",
    "imgp_unsupported",
    "ppan_apply",
    "studio_label_background",
    "studio_preview",
    "studio_render_failed",
    "studio_text_color",
];

/// What `pages/dashboard/studio/banners.html` shows.
#[derive(Serialize)]
struct BannersPage {
    is_off: bool,
    module: PageModule,
    /// Where the banner goes once it is used in a message.
    embed_builder: String,
    models: Vec<Model>,
    sizes: Vec<SegmentedChoice>,
    alignments: Vec<SegmentedChoice>,
    text: &'static Texts,
}

pub async fn banners(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let shell = page_frame::load(&engine, &visit.member, PATH).await?;
    let Some((shell, state)) = shell else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let page = BannersPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        embed_builder: link_to(id, "/embed-builder"),
        models: models(),
        sizes: sizes(),
        alignments: alignments(),
        text: kept_texts(TEXTS),
    };
    // `studio`: the modules of its scripts are declared with this name.
    Ok(visit.show(TEMPLATE, &shell, "studio", &page).await)
}
