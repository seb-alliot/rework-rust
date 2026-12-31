//! What the panel says and shows, and its message in the channel.
// Bot: ticketService.ts, `sendTicketSetupEmbed`; ticketPanelPublish.ts.
use std::fmt::Write;

use runique::{
    prelude::{serde_json::Value, *},
    translation::{Lang, t},
};

use crate::{
    cycle::{
        NotDone,
        limits::{
            panel_types::{PanelType, USUAL_EMOJI, colour},
            support_hours,
        },
        replaced, said,
    },
    records::journal,
    setup::settings::TicketSettings,
};
use base_database::server_part::ServerPart;
use base_discord::{
    requests::messages::{
        self, Author, Embed, Message, Page, Posted,
        components::{Button, Component, Style},
        container_with,
        menus::{Asked, Choice, Menu},
    },
    rights::bot_access::{NoAccess, open_to_bot},
    server_content::{
        channels,
        emojis::{Emojis, PartialEmoji},
        server,
    },
};
use base_writing::sent_values::{Filled, cut_text, length};

const OPENS: &str = "ticket:open_modal:";
const CHOOSES: &str = "ticket:select_type";

const LONGEST_TITLE: usize = 256;
const LONGEST_FOOT: usize = 2048;
const LONGEST_LABEL: usize = 80;
const LONGEST_CHOICE: usize = 100;
/// All the texts of a message of containers.
const LONGEST_PANEL: usize = 4000;
/// What the container adds to them: the marks of a title, of a foot.
const MARKS: usize = 100;
/// The messages an older panel is looked for among.
const RECENT: u8 = 50;
/// The buttons of a row.
const IN_A_ROW: usize = 5;

/// Sends the panel of the server, which replaces the one before, or the panel of the
/// kind `type_id`, in its own channel and beside the others.
pub async fn send(engine: &AEngine, guild_id: &str, type_id: Option<&str>) -> Result<(), NotDone> {
    let refused = |key: &str| NotDone::Refused(t(key).into_owned());
    let no_channel = || refused("api.ticket_panel_no_channel");
    let settings = TicketSettings::of_server(&engine.db, guild_id).await?;
    let settings = settings.ok_or_else(no_channel)?;
    let lang = journal::spoken(engine, guild_id).await;
    let own = match type_id {
        None => None,
        Some(type_id) => {
            let mut types = PanelType::all(&settings, &lang).into_iter();
            let chosen = types.find(|kind| kind.id == type_id);
            let chosen = chosen.filter(|kind| kind.panel_channel_id.is_some());
            Some(chosen.ok_or_else(|| refused("api.ticket_panel_type_needs_channel"))?)
        }
    };
    let of_type = own.as_ref().and_then(|kind| kind.panel_channel_id.clone());
    let channel_id = of_type.or_else(|| settings.ticket_channel_id.clone());
    let channel_id = channel_id
        .filter(|id| !id.is_empty())
        .ok_or_else(no_channel)?;
    // It has to be of the server: the identifier comes from the settings page.
    let channel = channels::to_write_in(guild_id, &channel_id).await?;
    let channel = channel.ok_or_else(|| refused("api.ticket_panel_channel_wrong"))?;

    let reason = said(&lang, "y3_ticket_panel_access_reason");
    match open_to_bot(guild_id, &channel, &reason).await {
        Ok(()) => {}
        Err(NoAccess::MayNotOpen) => {
            let why = t("bot.x11_channelaccess_no_manage_roles");
            return Err(NotDone::Refused(replaced(&why, &[("name", &channel.name)])));
        }
        Err(NoAccess::Discord(error)) => return Err(error.into()),
    }

    let types = types_shown(&settings, &lang);
    let panel = drawn(&settings, own.as_ref(), &types, &lang).await;
    let sent = messages::post(&channel.id, &panel).await?;
    if own.is_none() && channel.is_text() {
        remove_older(&channel.id, &sent, &types).await;
    }
    Ok(())
}

/// A text of the server, the bot's under `usual` when it wrote none.
fn or_usual(written: &str, lang: &Lang, usual: &str) -> String {
    match written.trim() {
        "" => said(lang, usual),
        written => written.to_string(),
    }
}

/// The types the panel of the server opens.
fn types_shown(settings: &TicketSettings, lang: &Lang) -> Vec<PanelType> {
    let label = or_usual(
        &settings.ticket_embed_button_text,
        lang,
        "ticket_default_panel_button",
    );
    let description = or_usual(
        &settings.ticket_embed_desc,
        lang,
        "ticket_default_panel_desc",
    );
    PanelType::all_or(settings, label, description)
}

fn filled(text: &Option<String>) -> Option<&str> {
    text.filled()
}

/// The panel of the server, or the one of the type `own`.
async fn drawn(
    settings: &TicketSettings,
    own: Option<&PanelType>,
    types: &[PanelType],
    lang: &Lang,
) -> Message {
    let emojis = Emojis::of_discord().await;
    let usual_text = or_usual(
        &settings.ticket_embed_desc,
        lang,
        "ticket_default_panel_desc",
    );
    let (title, text) = match own {
        Some(own) => (
            filled(&own.panel_title).unwrap_or(&own.label).to_string(),
            filled(&own.panel_desc)
                .or(filled(&own.description))
                .map_or(usual_text, str::to_string),
        ),
        None => {
            let title = &settings.ticket_embed_title;
            (
                or_usual(title, lang, "ticket_default_panel_title"),
                usual_text,
            )
        }
    };
    let mut text = emojis.draw(&text);
    if own.is_none() && !types.is_empty() && settings.ticket_panel_show_types {
        let heading = said(lang, "panel_tickets_types_heading");
        // Writing in a text can't fail.
        let _ = writeln!(text, "\n\n{heading}");
        for kind in types {
            let emoji = filled(&kind.emoji).unwrap_or(USUAL_EMOJI);
            let about = kind.description.as_deref().unwrap_or_default();
            let _ = writeln!(text, "{emoji} **{}** - {about}", kind.label);
        }
    }

    // The hours keep their place, however long the text is.
    let hours = support_hours::shown(settings, lang);
    let hours = hours.map_or_else(String::new, |hours| format!("\n\n{hours}"));
    let of_type = |kept: fn(&PanelType) -> &Option<String>| own.and_then(|kind| filled(kept(kind)));
    let foot = of_type(|kind| &kind.embed_footer).or(filled(&settings.ticket_embed_footer));
    let foot = match foot {
        Some(foot) => cut_text(&emojis.draw(foot), LONGEST_FOOT).to_string(),
        None => said(lang, "panel_tickets_default_footer"),
    };
    let author = settings.ticket_embed_author_name.as_deref();
    let author = emojis.draw(author.unwrap_or_default());
    let author = cut_text(&author, LONGEST_TITLE);
    let title = emojis.draw(&title);
    let title = cut_text(&title, LONGEST_TITLE);
    let taken: usize = [title, author, &foot, &hours].into_iter().map(length).sum();
    let room = LONGEST_PANEL.saturating_sub(MARKS + taken);
    let color = of_type(|kind| &kind.embed_color).unwrap_or(&settings.ticket_embed_color);
    let thumbnail = of_type(|kind| &kind.embed_thumbnail);
    let image = of_type(|kind| &kind.embed_image);
    let embed = Embed {
        title: title.to_string(),
        author: (!author.is_empty()).then(|| Author {
            name: author.to_string(),
            url: None,
        }),
        description: Some(format!("{}{hours}", cut_text(&text, room))),
        color: colour(color),
        footer: Some(foot),
        thumbnail: thumbnail
            .or(filled(&settings.ticket_embed_thumbnail))
            .map(str::to_string),
        image: image
            .or(filled(&settings.ticket_embed_image))
            .map(str::to_string),
        ..Embed::default()
    };

    let mut rows = match own {
        Some(own) => buttons(std::slice::from_ref(own), &emojis),
        None if settings.ticket_embed_type == "DROPDOWN" => vec![menu(types, &emojis, lang)],
        None => buttons(types, &emojis),
    };
    if own.is_none() && settings.ticket_history_panel_enabled {
        let label = said(lang, "panel_tickets_history_button");
        let history = Button::new(Style::Secondary, "ticket:history", label).with_emoji("🗂️");
        rows.push(Component::buttons(vec![history]));
    }
    Message::components(vec![container_with(&embed, rows).await])
}

fn buttons(types: &[PanelType], emojis: &Emojis) -> Vec<Component> {
    let button = |kind: &PanelType| {
        let label = cut_text(&kind.label, LONGEST_LABEL);
        let emoji = emojis.draw(filled(&kind.emoji).unwrap_or(USUAL_EMOJI));
        Button::new(kind.button_style, format!("{OPENS}{}", kind.id), label).with_emoji(&emoji)
    };
    let rows = types.chunks(IN_A_ROW);
    rows.map(|row| Component::buttons(row.iter().map(button).collect()))
        .collect()
}

fn menu(types: &[PanelType], emojis: &Emojis, lang: &Lang) -> Component {
    let choice = |kind: &PanelType| Choice {
        label: cut_text(&kind.label, LONGEST_LABEL).to_string(),
        value: kind.id.clone(),
        description: filled(&kind.description)
            .map(|text| cut_text(text, LONGEST_CHOICE).to_string()),
        emoji: filled(&kind.emoji).and_then(|emoji| PartialEmoji::written(&emojis.draw(emoji))),
        is_chosen: false,
    };
    let asked = Asked::one(CHOOSES, said(lang, "panel_tickets_select_placeholder"));
    Component::menu(Menu::of_choices(asked, types.iter().map(choice).collect()))
}

/// The names the bot knows the buttons and the menus of a message under.
fn names_in<'a>(parts: &'a [Value], names: &mut Vec<&'a str>) {
    for part in parts {
        names.extend(part["custom_id"].as_str().filter(|name| !name.is_empty()));
        if let Some(parts) = part["components"].as_array() {
            names_in(parts, names);
        }
    }
}

/// Whether `message` is a panel of the server: one of a single type stays, and so do
/// the other messages of the bot with buttons.
fn is_panel(message: &Posted, bot_id: &str, types_there: &[&str]) -> bool {
    if message.author.id != bot_id {
        return false;
    }
    let mut names = Vec::new();
    names_in(&message.components, &mut names);
    if let [only] = names[..]
        && let Some(type_id) = only.strip_prefix(OPENS)
        && types_there.contains(&type_id)
    {
        return false;
    }
    names
        .iter()
        .any(|name| *name == CHOOSES || name.starts_with(OPENS))
}

/// Removes the panels before the one `sent`: a failure leaves two, which both work.
async fn remove_older(channel_id: &str, sent: &str, types: &[PanelType]) {
    let read = tokio::try_join!(
        messages::history(channel_id, RECENT, Page::Before(sent)),
        server::bot_id(),
    );
    let (older, bot_id) = match read {
        Ok(read) => read,
        Err(error) => {
            tracing::warn!(%error, channel_id, "anciens panneaux de tickets illisibles");
            return;
        }
    };
    let own = types
        .iter()
        .filter(|kind| kind.panel_channel_id.as_deref() == Some(channel_id));
    let own: Vec<&str> = own.map(|kind| kind.id.as_str()).collect();
    for panel in older
        .iter()
        .filter(|message| is_panel(message, &bot_id, &own))
    {
        if let Err(error) = messages::remove(channel_id, &panel.id, "").await {
            tracing::warn!(%error, channel_id, "ancien panneau de tickets non retiré");
        }
    }
}
