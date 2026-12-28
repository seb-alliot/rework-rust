//! `/dashboard/{guild_id}/stickers`, as `Stickers.svelte`: images and texts laid on a
//! square, to download or to add to the server. `stickers.js` draws the image, which the
//! server hands over to the bot to make the sticker.
mod routes;

pub use routes::routes;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json::from_value, *},
};

use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::ask_bot,
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use forms_studio::DrawnSticker;
use tools::{
    forms::htmx_forms::{accepted, refused, with_failure_message},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/studio/stickers.html";
/// The places alone, once a sticker is added.
const PART: &str = "pages/dashboard/studio/_sticker_places.html";
const PATH: &str = "/stickers";
/// It has no module of its own.
const SETTINGS: &str = "settings";

const TEXTS: &[&str] = &[
    "banner_download",
    "banner_settings",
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
    "imgp_unreadable",
    "ppan_apply",
    "sticker_add_image",
    "sticker_add_text",
    "sticker_back",
    "sticker_blur",
    "sticker_canvas",
    "sticker_create",
    "sticker_delete",
    "sticker_desc",
    "sticker_duplicate",
    "sticker_front",
    "sticker_full",
    "sticker_gradient",
    "sticker_gradient_end",
    "sticker_hide",
    "sticker_layer_image",
    "sticker_layer_text",
    "sticker_layers",
    "sticker_name",
    "sticker_new_text",
    "sticker_no_layer",
    "sticker_opacity",
    "sticker_redo",
    "sticker_rotation",
    "sticker_shadow",
    "sticker_shadow_color",
    "sticker_show",
    "sticker_size",
    "sticker_slots",
    "sticker_tag",
    "sticker_title",
    "sticker_too_big",
    "sticker_undo",
    "studio_label_text",
    "studio_no_permission",
    "studio_outline_color",
    "studio_preview",
    "studio_render_failed",
    "studio_text_color",
];

/// The places for stickers on the server, as the bot counts them.
#[derive(Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct Places {
    used: u32,
    total: u32,
    can_upload: bool,
}

/// What `PART` shows.
#[derive(Serialize)]
struct ShownPlaces {
    places: Option<Places>,
    text: &'static Texts,
}

/// What `pages/dashboard/studio/stickers.html` shows.
#[derive(Serialize)]
struct StickersPage {
    module: PageModule,
    /// Where a new sticker is sent.
    address: String,
    /// `None` when the bot doesn't answer.
    places: Option<Places>,
    text: &'static Texts,
}

pub async fn stickers(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (shell, places) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.ask_bot::<Places>("/stickers"),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let page = StickersPage {
        module: PageModule::of(&state, visit.guild_id(), SETTINGS, PATH),
        address: link_to(visit.guild_id(), &format!("{PATH}/add")),
        places,
        text: kept_texts(TEXTS),
    };
    // `studio`: the modules of its scripts are declared with this name.
    Ok(visit.show(TEMPLATE, &shell, "studio", &page).await)
}

/// `POST /stickers/add`: the bot checks who may, and adds the sticker to the server.
/// Answers with the places left.
pub async fn add_sticker(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let added = async {
        let form = accepted::<DrawnSticker>(&request, DrawnSticker::NAME).await?;
        ask_bot(&visit, Method::POST, "/stickers", &form.body()).await
    };
    let answer = match added.await {
        Ok(answer) => answer,
        Err(why) => {
            let back = link_to(visit.guild_id(), PATH);
            return Ok(refused(&request, why, &back).await);
        }
    };
    let shown = ShownPlaces {
        places: from_value(answer).ok(),
        text: kept_texts(TEXTS),
    };
    let shown = render_page(request, PART, None, "studio", &shown);
    Ok(with_failure_message(shown, &text("sticker_created")))
}
