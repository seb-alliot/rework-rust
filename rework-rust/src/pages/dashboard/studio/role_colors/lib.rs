//! `/dashboard/{guild_id}/role-colors`, as `RoleColors.svelte`: a name shown in a color
//! on both themes of Discord, before the bot gives this color to a role.
//! `role_colors.js` draws the preview.
mod routes;

pub use routes::routes;

use runique::{http::request::Request as Page, prelude::*};

use base_discord::server_content::server::{self, Server};
use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::ask_bot,
    layout::{page_frame, page_module::PageModule},
    visit::{
        member_visit::{OwnVisit, Visit},
        server_choices::roles_to_give,
    },
};
use forms_studio::RoleColor;
use tools::{
    forms::{
        form_choices::Choice,
        htmx_forms::{accepted, is_from_htmx, leaving_for, refused, with_failure_message},
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/studio/role_colors.html";
const PATH: &str = "/role-colors";
/// It has no module of its own.
const SETTINGS: &str = "settings";

const PALETTE: [&str; 12] = [
    "#f87171", "#fb923c", "#fbbf24", "#a3e635", "#34d399", "#22d3ee", "#60a5fa", "#818cf8",
    "#c084fc", "#f472b6", "#94a3b8", "#e2e8f0",
];
/// The color the page opens on.
const FIRST_COLOR: &str = "#60a5fa";
/// What Discord shows a name on, with the name of its theme.
const GROUNDS: [(&str, &str); 2] = [
    ("#313338", "rolecolor_dark"),
    ("#ffffff", "rolecolor_light"),
];

const TEXTS: &[&str] = &[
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
    "ppan_apply",
    "rolecolor_apply",
    "rolecolor_desc",
    "rolecolor_member",
    "rolecolor_palette",
    "rolecolor_pick",
    "rolecolor_role",
    "rolecolor_title",
    "studio_layer_color",
    "studio_preview",
];

#[derive(Serialize)]
struct Ground {
    color: &'static str,
    /// Said when the color is hard to read on it.
    warning: String,
}

/// What `pages/dashboard/studio/role_colors.html` shows.
#[derive(Serialize)]
struct RoleColorsPage {
    module: PageModule,
    address: String,
    roles: Vec<Choice>,
    palette: [&'static str; 12],
    first_color: &'static str,
    grounds: Vec<Ground>,
    text: &'static Texts,
}

pub async fn role_colors(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (shell, server) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        server::server(visit.guild_id()),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let server = server.ok();
    let server = server.as_ref().and_then(|server| server.as_ref().as_ref());
    let page = RoleColorsPage {
        module: PageModule::of(&state, visit.guild_id(), SETTINGS, PATH),
        address: link_to(visit.guild_id(), PATH),
        roles: server.map(roles).unwrap_or_default(),
        palette: PALETTE,
        first_color: FIRST_COLOR,
        grounds: GROUNDS
            .into_iter()
            .map(|(color, theme)| Ground {
                color,
                warning: text_with("rolecolor_low_contrast", &[("theme", &text(theme))]),
            })
            .collect(),
        text: kept_texts(TEXTS),
    };
    // `studio`: the modules of its scripts are declared with this name.
    Ok(visit.show(TEMPLATE, &shell, "studio", &page).await)
}

fn roles(server: &Server) -> Vec<Choice> {
    let roles = roles_to_give(server).into_iter();
    roles
        .map(|role| Choice {
            id: role.id.clone(),
            name: role.name.clone(),
        })
        .collect()
}

/// `POST /role-colors/apply`: the bot checks who may, and changes the role.
pub async fn apply_color(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), PATH);
    let applied = async {
        let form = accepted::<RoleColor>(&request, RoleColor::NAME).await?;
        ask_bot(&visit, Method::POST, "/studio/role-color", &form.body()).await
    };
    if let Err(why) = applied.await {
        return Ok(refused(&request, why, &back).await);
    }
    let said = text("rolecolor_applied");
    if !is_from_htmx(&request.headers) {
        runique::success!(request.notices => said);
        return Ok(leaving_for(&request, &back));
    }
    // The page stays as it is.
    let nothing = StatusCode::NO_CONTENT.into_response();
    Ok(with_failure_message(nothing, &said))
}
