//! The menu that closes the thread: what it says, and its choices as buttons or as a list.
use runique::translation::Lang;

use crate::menu::{BUTTON, LIST};
use base_discord::{
    requests::messages::{
        Embed,
        components::{Button, Component, Style},
        menus::{Asked, Choice, Menu},
    },
    server_content::emojis::PartialEmoji,
};
use base_writing::{format::is_hex_color, sent_values::cut_text};
use discord_shared::language::said;
use entities_servers::{
    welcome_menu_page::Model as Page, welcome_thread_config::Model as Settings,
};

const USUAL_COLOR: u32 = 0x58_65f2;
const MOST_PAGES: usize = 25;
const BUTTONS_BY_ROW: usize = 5;
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 4096;
const LONGEST_PLACEHOLDER: usize = 150;
const LONGEST_CHOICE: usize = 100;
const LONGEST_BUTTON: usize = 80;

pub fn embed_of(settings: &Settings, title: &str, description: &str) -> Embed {
    Embed {
        title: cut_text(title, LONGEST_TITLE).to_string(),
        description: Some(cut_text(description, LONGEST_DESCRIPTION).to_string()),
        color: embed_color(&settings.embed_color),
        image: address(settings.embed_image_url.as_deref()),
        thumbnail: address(settings.embed_thumbnail_url.as_deref()),
        ..Embed::default()
    }
}

/// The color written `#rrggbb`, the usual one for anything else.
pub fn embed_color(written: &str) -> u32 {
    let written = written.trim();
    let digits = is_hex_color(written).then(|| written.trim_start_matches('#'));
    digits
        .and_then(|digits| u32::from_str_radix(digits, 16).ok())
        .unwrap_or(USUAL_COLOR)
}

/// The address of a picture, when there is one.
pub fn address(chosen: Option<&str>) -> Option<String> {
    chosen.filter(|url| !url.is_empty()).map(str::to_string)
}

/// The choices, in one list or in rows of buttons; nothing without a choice.
pub fn rows_of(settings: &Settings, pages: &[Page], lang: Lang) -> Vec<Component> {
    let pages = &pages[..Ord::min(pages.len(), MOST_PAGES)];
    if pages.is_empty() {
        return Vec::new();
    }
    if settings.menu_style != "select" {
        return pages
            .chunks(BUTTONS_BY_ROW)
            .map(|row| Component::buttons(row.iter().map(button).collect()))
            .collect();
    }
    let placeholder = match cut_text(&settings.menu_placeholder, LONGEST_PLACEHOLDER) {
        "" => said(lang, "x6_wthread_menu_placeholder"),
        own => own.to_string(),
    };
    let choices = pages.iter().map(choice).collect();
    let menu = Menu::of_choices(Asked::one(LIST, placeholder), choices);
    vec![Component::menu(menu)]
}

fn choice(page: &Page) -> Choice {
    let summary = page.summary.as_deref().filter(|text| !text.is_empty());
    Choice {
        label: cut_text(&page.label, LONGEST_CHOICE).to_string(),
        value: page.id.clone(),
        description: summary.map(|text| cut_text(text, LONGEST_CHOICE).to_string()),
        emoji: page.emoji.as_deref().and_then(PartialEmoji::written),
        is_chosen: false,
    }
}

fn button(page: &Page) -> Button {
    let label = cut_text(&page.label, LONGEST_BUTTON);
    let link = page.link_url.as_deref().filter(|url| !url.is_empty());
    let button = match (page.action_type.as_str(), link) {
        // Discord opens it by itself: the bot isn't told.
        ("LINK", Some(url)) => Button::link(url, label),
        (kind, _) => {
            let style = if kind == "ROLE" {
                Style::Success
            } else {
                Style::Secondary
            };
            Button::new(style, format!("{BUTTON}{}", page.id), label)
        }
    };
    match page.emoji.as_deref() {
        None | Some("") => button,
        Some(emoji) => button.with_emoji(emoji),
    }
}
