//! `/dashboard/{guild_id}/channel-names`, as `ChannelNames.svelte`: one style for the
//! names of the channels, shown for each before the bot renames those picked.
//! `channel_names.js` writes the new names.
mod routes;

pub use routes::routes;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success, warning,
};

use base_discord::server_content::{
    channel_lists,
    server::{self, Server},
};
use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::ask_bot,
    layout::{page_frame, page_module::PageModule},
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use forms_studio::ChannelNames;
use tools::{
    forms::{
        form_choices::Choice,
        htmx_forms::{accepted, is_from_htmx, leaving_for, refused, telling_script},
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/studio/channel_names.html";
/// The channels alone, once they are renamed.
const PART: &str = "pages/dashboard/studio/_channel_names_list.html";
const PATH: &str = "/channel-names";
/// It has no module of its own.
const SETTINGS: &str = "settings";
/// What the bot renames at once.
const MOST_AT_ONCE: usize = 50;
const SEPARATORS: [&str; 5] = ["・", "┃", "︱", "｜", "-"];
/// Tells the script of the page what became of the names it sent.
const RENAMED: &str = "kotbo:renamed";

const TEXTS: &[&str] = &[
    "banner_settings",
    "channames_a11y",
    "channames_apply",
    "channames_confirm",
    "channames_confirm_title",
    "channames_desc",
    "channames_emoji",
    "channames_emoji_hint",
    "channames_select_all",
    "channames_select_none",
    "channames_separator",
    "channames_title",
    "channames_undo",
    "studio_label_font",
    "studio_preview",
    "studio_weight_bold",
    "studio_weight_regular",
];

/// What `pages/dashboard/studio/channel_names.html` shows.
#[derive(Serialize)]
struct ChannelNamesPage {
    module: PageModule,
    address: String,
    channels: Vec<Choice>,
    separators: [&'static str; 5],
    most: usize,
    text: &'static Texts,
}

/// What `PART` shows.
#[derive(Serialize)]
struct RenamedChannels {
    channels: Vec<Choice>,
}

pub async fn channel_names(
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
    let page = ChannelNamesPage {
        module: PageModule::of(&state, visit.guild_id(), SETTINGS, PATH),
        address: link_to(visit.guild_id(), PATH),
        channels: server.map(channels).unwrap_or_default(),
        separators: SEPARATORS,
        most: MOST_AT_ONCE,
        text: kept_texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "names", &page).await)
}

/// The channels to rename: no thread among them.
fn channels(server: &Server) -> Vec<Choice> {
    let text_of =
        |channel: &Value, key: &str| channel[key].as_str().unwrap_or_default().to_string();
    channel_lists::writable(server)
        .iter()
        .filter(|channel| channel["type"] != "thread")
        .map(|channel| Choice {
            id: text_of(channel, "id"),
            name: text_of(channel, "name"),
        })
        .collect()
}

/// `POST /channel-names/rename`: the bot checks who may, renames what Discord lets it,
/// and names the channels it couldn't.
pub async fn rename_channels(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), PATH);
    let (asked, failed) = match rename(&visit, &request).await {
        Ok(counts) => counts,
        Err(why) => return Ok(refused(&request, why, &back).await),
    };
    let (said, tone) = if failed > 0 {
        (told("channames_partial", failed), "error")
    } else {
        (told("channames_done", asked), "success")
    };
    if !is_from_htmx(&request.headers) {
        if failed > 0 {
            warning!(request.notices => said);
        } else {
            success!(request.notices => said);
        }
        return Ok(leaving_for(&request, &back));
    }
    // As they are now: the answer kept for a few seconds has their former names.
    let server = server::ask_server(visit.guild_id()).await.ok().flatten();
    let Some(server) = server else {
        return Ok(leaving_for(&request, &back));
    };
    let list = RenamedChannels {
        channels: channels(&server),
    };
    let list = render_page(request, PART, None, "names", &list);
    let detail = json!({ "text": said, "tone": tone });
    Ok(telling_script(list, None, RENAMED, &detail))
}

/// How many channels were to be renamed, and how many weren't.
async fn rename(visit: &Visit, request: &Page) -> Result<(usize, usize), Failure> {
    let form = accepted::<ChannelNames>(request, ChannelNames::NAME).await?;
    let nothing = StrMap::default();
    let sent = request.prisme.checked_data().unwrap_or(&nothing);
    let path = "/studio/channel-names";
    let answer = ask_bot(visit, Method::POST, path, &form.body(sent)).await?;
    let failed = answer["failed"].as_array().map_or(0, Vec::len);
    Ok((form.count(), failed))
}

fn told(name: &str, count: usize) -> String {
    text_with(name, &[("count", &count.to_string())])
}
