//! `/dashboard/{guild_id}/studio`, as `Studio.svelte`: badges and words made of emojis,
//! the icon of a role, a text that scrolls, every emoji of Discord, and those of the
//! server. The images are drawn by `components/studio/`, the bot puts them on Discord.
mod drawn_images;
mod library;
mod page_texts;
mod routes;

pub use routes::routes;

use runique::{http::request::Request as Page, prelude::*};

use base_discord::server_content::server;
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    visit::{
        member_visit::{Visit, render_page},
        server_choices::roles_to_give,
    },
};
use library::{Library, ServerEmojis, Slots};
use page_texts::TEXTS;
use tools::{
    discord::emojis::Emojis,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/studio/maker.html";
/// What htmx asks for alone.
const PART: &str = "pages/dashboard/studio/_maker_tool.html";
const PATH: &str = "/studio";
const MODULE: &str = "studio";
/// Where the tool picked is put.
const TOOL_ID: &str = "studio-tool";

/// The tool shown, with what only it needs.
#[derive(Serialize)]
#[serde(tag = "name", content = "content", rename_all = "lowercase")]
enum StudioTool {
    Badge(Room),
    Text(Room),
    Role(Vec<RoleChoice>),
    Gif,
    /// Its panel is always in the page: the script of the emojis finds it once.
    Emojis,
    Library(Library),
}

/// The room left on the server for the emojis of a row.
#[derive(Default, Serialize)]
struct Room {
    slots: Option<Slots>,
    can_upload: bool,
}

#[derive(Serialize)]
struct RoleChoice {
    id: String,
    name: String,
    /// `#5865f2`
    color: String,
}

/// What `_maker_tool.html` shows.
#[derive(Serialize)]
struct ShownTool<'a> {
    tool: &'a StudioTool,
    emojis_address: String,
    role_icon_address: String,
    text: &'static Texts,
}

/// What `maker.html` shows around it.
#[derive(Serialize)]
struct StudioPage<'a> {
    #[serde(flatten)]
    shown: ShownTool<'a>,
    module: PageModule,
    address: String,
    tools: Vec<ToolChoice>,
    meter: Option<Meter>,
    emojis: Emojis,
}

#[derive(Serialize)]
struct ToolChoice {
    value: &'static str,
    label: String,
}

/// The places taken by the emojis that don't move.
#[derive(Serialize)]
struct Meter {
    used: u32,
    total: u32,
    percent: u32,
}

impl From<Slots> for Meter {
    fn from(Slots { used, total }: Slots) -> Self {
        let percent = (used * 100).checked_div(total).unwrap_or(0);
        Self {
            used,
            total,
            percent: Ord::min(percent, 100),
        }
    }
}

impl StudioTool {
    async fn ask(visit: &Visit, name: Option<&str>) -> Self {
        match name {
            Some("text") => Self::Text(Room::ask(visit).await),
            Some("role") => Self::Role(given_roles(visit).await),
            Some("gif") => Self::Gif,
            Some("emojis") => Self::Emojis,
            Some("library") => Self::Library(Library::ask(visit).await),
            _ => Self::Badge(Room::ask(visit).await),
        }
    }

    /// The same, with the places taken by the emojis, which some of the tools know.
    async fn ask_with_slots(visit: &Visit, name: Option<&str>) -> (Self, Option<Slots>) {
        if !matches!(name, Some("role" | "gif" | "emojis" | "library")) {
            let tool = Self::ask(visit, name).await;
            let slots = match &tool {
                Self::Badge(room) | Self::Text(room) => room.slots,
                _ => None,
            };
            return (tool, slots);
        }
        let (tool, room) = tokio::join!(Self::ask(visit, name), Room::ask(visit));
        (tool, room.slots)
    }
}

impl Room {
    async fn ask(visit: &Visit) -> Self {
        let server = visit.ask_bot::<ServerEmojis>("/emojis").await;
        server.map_or_else(Self::default, |server| Self {
            slots: Some(server.slots),
            can_upload: server.can_upload,
        })
    }
}

fn tool_choices() -> Vec<ToolChoice> {
    [
        ("badge", text("studio_tab_badge")),
        ("text", text("studio_tab_text")),
        ("role", text("studio_tab_role")),
        // The name of the format, in every language.
        ("gif", "GIF".to_string()),
        ("emojis", text("studio_tab_emojis")),
        ("library", text("studio_tab_library")),
    ]
    .into_iter()
    .map(|(value, label)| ToolChoice { value, label })
    .collect()
}

/// None when Discord doesn't answer.
async fn given_roles(visit: &Visit) -> Vec<RoleChoice> {
    let server = server::server(visit.guild_id()).await.ok();
    let Some(server) = server.as_ref().and_then(|server| server.as_ref().as_ref()) else {
        return Vec::new();
    };
    let roles = roles_to_give(server).into_iter();
    roles
        .map(|role| RoleChoice {
            id: role.id.clone(),
            name: role.name.clone(),
            color: format!("#{:06x}", role.color),
        })
        .collect()
}

fn role_icon_address(guild_id: &str) -> String {
    link_to(guild_id, &format!("{PATH}/role-icon"))
}

fn shown_tool<'a>(guild_id: &str, tool: &'a StudioTool) -> ShownTool<'a> {
    ShownTool {
        tool,
        emojis_address: link_to(guild_id, &format!("{PATH}/emojis/add")),
        role_icon_address: role_icon_address(guild_id),
        text: kept_texts(TEXTS),
    }
}

/// `tool` alone. `studio`: the modules of its scripts are declared with this name.
fn show_tool(request: Page, guild_id: &str, tool: &StudioTool) -> Response {
    render_page(request, PART, None, "studio", &shown_tool(guild_id, tool))
}

/// `GET /studio?tool=library`, or alone for htmx.
pub async fn studio(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let guild_id = visit.guild_id();
    let target = request.headers.get("hx-target");
    let asked = request.get_query("tool");
    if target.is_some_and(|target| target.as_bytes() == TOOL_ID.as_bytes()) {
        let tool = StudioTool::ask(&visit, asked).await;
        return Ok(show_tool(request, guild_id, &tool));
    }
    let (shell, (tool, slots)) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        StudioTool::ask_with_slots(&visit, asked),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let page = StudioPage {
        shown: shown_tool(guild_id, &tool),
        module: PageModule::of(&state, guild_id, MODULE, PATH),
        address: link_to(guild_id, PATH),
        tools: tool_choices(),
        meter: slots.map(Meter::from),
        emojis: Emojis::of(guild_id),
    };
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "studio",
        &page,
    ))
}
