//! The choices of the menu that closes the welcome thread: a page to read, a link, or a
//! role (`handleWelcomeMenuInteraction`).
mod exclusive;
mod roles;

use runique::prelude::tracing;

use super::{
    texts,
    thread::presentation::{address, embed_color},
};
use base_discord::{
    Refusal,
    requests::messages::{Embed, Message},
    server_content::server,
};
use base_writing::sent_values::cut_text;
use discord_shared::{checks::failures::Failed, language::said, sending::calls::ComponentCall};
use entities_servers::welcome_menu_page::Model as Page;
use guild_welcome::thread::page_named;

pub const BUTTON: &str = "wpage:";
pub const LIST: &str = "wpage_select";

const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 4096;

pub async fn answer(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let page_id = match call.custom_id.strip_prefix(BUTTON) {
        Some(named) => named.split(':').next(),
        None => call.values.first().map(String::as_str),
    };
    let Some(page_id) = page_id.filter(|id| !id.is_empty()) else {
        return Ok(());
    };
    // Before anything is read: a change of role may outlast the three seconds. Refused, the
    // role chosen is still given.
    if let Err(failure) = call.answer_later_privately().await {
        tracing::warn!(%failure, guild_id, "réponse du menu d'accueil non différée");
    }

    let Some(page) = page_named(&call.engine.db, guild_id, page_id).await? else {
        return tell(call, said(call.lang, "x6_wthread_page_gone")).await;
    };
    match page.action_type.as_str() {
        "ROLE" => tell(call, roles::change(call, guild_id, &page).await).await,
        "LINK" => {
            let url = page.link_url.as_deref().map(str::trim);
            let text = match url.filter(|url| !url.is_empty()) {
                Some(url) => format!("🔗 {url}"),
                None => said(call.lang, "x6_wthread_no_link"),
            };
            tell(call, text).await
        }
        _ => show(call, guild_id, &page).await,
    }
}

async fn tell(call: &ComponentCall, text: String) -> Result<(), Failed> {
    call.edit_answer(&Message::text(text)).await
}

async fn show(call: &ComponentCall, guild_id: &str, page: &Page) -> Result<(), Failed> {
    let title = page.embed_title.as_deref().unwrap_or_default();
    let description = page.embed_description.as_deref().unwrap_or_default();
    let server = server::server(guild_id).await.map_err(Refusal::from)?;
    let member = call.described_member();
    let (title, description) = match (server.as_ref(), &member) {
        (Some(server), Some(member)) => {
            let counts = texts::counts_for(guild_id, &[title, description]).await;
            let filled = |text| texts::filled(text, server, member, counts);
            (filled(title), filled(description))
        }
        _ => {
            tracing::warn!(
                guild_id,
                "serveur ou membre illisible, page d'accueil montrée telle quelle"
            );
            (title.to_string(), description.to_string())
        }
    };
    let embed = Embed {
        title: cut_text(&title, LONGEST_TITLE).to_string(),
        description: Some(cut_text(&description, LONGEST_DESCRIPTION).to_string()),
        color: embed_color(&page.embed_color),
        image: address(page.embed_image_url.as_deref()),
        thumbnail: address(page.embed_thumbnail_url.as_deref()),
        ..Embed::default()
    };
    call.edit_answer(&Message::embed(embed)).await
}
