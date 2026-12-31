//! `/wiki`: a page of the wiki of the server's site, shown in the channel. Everybody reads
//! the answer: only the pages open to all are looked through
//! (`apps/bot/src/commands/community/wiki.ts`).
use base_discord::requests::messages::{
    Author, Embed, Message,
    components::{Button, Component},
};
use base_settings::SETTINGS;
use base_writing::{
    format::{iso_date, without_accents},
    sent_values::{cut_text, length},
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    module::{Command, Module},
    screens::panels::PRIMARY,
    sending::calls::{CommandCall, Suggestion},
};
use entities_websites::community_site as site;
use guild_community_site::content::wiki::{self, Quoted};

/// As in the registry of the modules.
const SITE_WIKI: &str = "site_wiki";
const PAGE: &str = "page";
/// Before the identifier of a page, once chosen among the suggestions.
const CHOSEN: &str = "id:";
const LONGEST_TITLE: usize = 256;

pub static MODULE: Module = Module {
    commands: &[Command::typed("wiki", |call| Box::pin(find(call)))
        .completed_by(|call| Box::pin(complete(call)))],
    ..Module::of(Some(SITE_WIKI))
};

async fn complete(call: &CommandCall) -> Result<(), Failed> {
    const LONGEST_NAME: usize = 100;
    const MOST: usize = 25;

    let db = &call.engine.db;
    let site = match &call.guild_id {
        Some(guild_id) => wiki::open_site(db, guild_id).await?,
        None => None,
    };
    let Some(site) = site else {
        return call.suggest(&[]).await;
    };
    let typed = without_accents(call.typed().map_or("", |(_, typed)| typed).trim());
    let suggestions: Vec<Suggestion> = wiki::public_pages(db, &site.id)
        .await?
        .iter()
        .filter(|page| without_accents(page.title()).contains(&typed))
        .take(MOST)
        .map(|page| Suggestion {
            name: cut_text(page.title(), LONGEST_NAME).to_string(),
            value: format!("{CHOSEN}{}", page.id),
        })
        .collect();
    call.suggest(&suggestions).await
}

async fn find(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return refuse(call, said(call.lang, "site_cmd_wiki_guild_only")).await;
    };
    let db = &call.engine.db;
    let Some(site) = wiki::open_site(db, guild_id).await? else {
        return refuse(call, said(call.lang, "site_cmd_wiki_no_site")).await;
    };
    let typed = call.text(PAGE).unwrap_or_default().trim();
    if let Some(id) = typed.strip_prefix(CHOSEN)
        && let Some(page) = wiki::public_page(db, &site.id, id).await?
    {
        return show(call, &site, &page).await;
    }
    list(call, &site, typed).await
}

async fn refuse(call: &CommandCall, why: String) -> Result<(), Failed> {
    call.answer_privately(&Message::text(why)).await
}

fn address_of(site: &site::Model, page: &Quoted) -> String {
    let dashboard = SETTINGS.dashboard_url.trim_end_matches('/');
    format!("{dashboard}/s/{}/wiki/{}", site.slug, page.slug)
}

async fn show(call: &CommandCall, site: &site::Model, page: &Quoted) -> Result<(), Failed> {
    const LONGEST_SUMMARY: usize = 600;

    let address = address_of(site, page);
    let mut summary = page.summary();
    if length(&summary) > LONGEST_SUMMARY {
        let start = cut_text(&summary, LONGEST_SUMMARY - 3).trim_end();
        summary = format!("{start}…");
    }
    let name = match &site.name {
        Some(name) => name.clone(),
        None => call
            .server_name()
            .await
            .unwrap_or_else(|| "Wiki".to_string()),
    };
    let embed = Embed {
        author: Some(Author {
            name: format!("📚 {name}"),
            url: None,
        }),
        title: cut_text(page.title(), LONGEST_TITLE).to_string(),
        url: Some(address.clone()),
        description: Some(summary).filter(|summary| !summary.is_empty()),
        color: PRIMARY,
        timestamp: page.published_at.as_ref().map(iso_date).unwrap_or_default(),
        ..Embed::default()
    };
    let open = Button::link(address, said(call.lang, "site_cmd_wiki_open"));
    let message = Message::embed(embed).with_components(vec![Component::buttons(vec![open])]);
    call.answer(&message).await
}

/// The pages that hold what was typed.
async fn list(call: &CommandCall, site: &site::Model, typed: &str) -> Result<(), Failed> {
    const LONGEST_QUERY: usize = 80;
    const LONGEST_EXTRACT: usize = 220;
    const LONGEST_LIST: usize = 4000;
    const MOST: u64 = 5;

    let query = [("query", cut_text(typed, LONGEST_QUERY))];
    let found = wiki::search(&call.engine.db, &site.id, typed, MOST).await?;
    if found.is_empty() {
        let why = said_with(call.lang, "site_cmd_wiki_not_found", &query);
        return refuse(call, why).await;
    }
    let lines: Vec<String> = found
        .iter()
        .map(|found| {
            let title = found.page.title().replace(['[', ']'], "");
            let address = address_of(site, &found.page);
            let extract = cut_text(&found.extract, LONGEST_EXTRACT);
            format!("**[{title}]({address})**\n{extract}")
        })
        .collect();
    let title = said_with(call.lang, "site_cmd_wiki_results", &query);
    let embed = Embed {
        title: cut_text(&title, LONGEST_TITLE).to_string(),
        description: Some(cut_text(&lines.join("\n\n"), LONGEST_LIST).to_string()),
        color: PRIMARY,
        ..Embed::default()
    };
    call.answer(&Message::embed(embed)).await
}
