//! The embeds an automation sends, and the menu of answers under them.
// Bot: workflow/embedMessage.ts and workflow/infoMenu.ts.
use reqwest::Url;
use runique::prelude::serde_json::Value;

use super::{LONGEST_MESSAGE, buttons::with_lines, setting, text_in};
use base_discord::requests::messages::{
    Embed,
    components::Component,
    menus::{Asked, Choice, Menu},
};
use base_writing::sent_values::{cut_text, length};
use guild_workflows::{effects::ActionCall, values::as_text};

const USUAL_COLOR: u32 = 0x5865f2;

/// The most Discord puts in a menu.
const MOST_ITEMS: usize = 25;
const LONGEST_LABEL: usize = 100;

const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 4096;
const LONGEST_FOOTER: usize = 2048;
const LONGEST_ADDRESS: usize = 2000;

/// An entry of the menu, and what choosing it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuItem {
    pub label: String,
    pub text: String,
}

/// Those `written` in a node, one by line, `Label | Text`. A line without both is left out:
/// the menu never keeps a message from being sent.
pub fn menu_items(written: &str) -> Vec<MenuItem> {
    let items = written.split('\n').filter_map(|line| {
        let (label, text) = line.split_once('|')?;
        let label = cut_text(label.trim(), LONGEST_LABEL);
        let text = with_lines(text.trim(), LONGEST_MESSAGE);
        (!label.is_empty() && !text.is_empty()).then(|| MenuItem {
            label: label.to_string(),
            text,
        })
    });
    items.take(MOST_ITEMS).collect()
}

/// The menu of those `set` in the node, answered by their place. None for a graph never
/// saved, as for the buttons.
pub(super) fn menu(workflow_id: &str, node_id: &str, set: &Value) -> Option<Component> {
    if workflow_id.is_empty() || node_id.is_empty() {
        return None;
    }
    let items = menu_items(set.as_str()?).into_iter().enumerate();
    let choices: Vec<_> = items
        .map(|(place, item)| Choice {
            label: item.label,
            value: place.to_string(),
            ..Choice::default()
        })
        .collect();
    let asked = Asked::one(
        format!("wfinfo:{workflow_id}:{node_id}"),
        "Plus d’informations",
    );
    (!choices.is_empty()).then(|| Component::menu(Menu::of_choices(asked, choices)))
}

/// The embed the ports of the action describe, `None` without a title nor a description.
/// The icon of its footer isn't kept: no container shows one, in the TypeScript bot either.
pub(super) fn embed_of(call: ActionCall<'_>) -> Option<Embed> {
    let title = text_in(call, "title");
    let title = cut_text(&title, LONGEST_TITLE);
    let description = text_in(call, "description");
    let description = cut_text(&description, LONGEST_DESCRIPTION);
    if title.is_empty() && description.is_empty() {
        return None;
    }
    let some = |text: &str| (!text.is_empty()).then(|| text.to_string());
    let footer = text_in(call, "footer");
    Some(Embed {
        title: title.to_string(),
        description: some(description),
        color: color_in(&as_text(setting(call, "color"))),
        footer: some(cut_text(footer.trim(), LONGEST_FOOTER)),
        thumbnail: shown_picture(&text_in(call, "thumbnail")),
        image: shown_picture(&text_in(call, "image")),
        ..Embed::default()
    })
}

/// The number `written` starts with, in hexadecimal, as `parseInt` reads it.
fn color_in(written: &str) -> u32 {
    let written = written.replacen('#', "", 1);
    let written = written.trim_start();
    let end = written.find(|letter: char| !letter.is_ascii_hexdigit());
    let digits = &written[..end.unwrap_or(written.len())];
    u32::from_str_radix(digits, 16).unwrap_or(USUAL_COLOR)
}

/// Discord only shows the pictures of an `https` address: any other is left out.
fn shown_picture(address: &str) -> Option<String> {
    let address = address.trim();
    let is_shown = length(address) <= LONGEST_ADDRESS
        && Url::parse(address).is_ok_and(|address| address.scheme() == "https");
    is_shown.then(|| address.to_string())
}
