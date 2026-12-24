//! The published menus, each as its members see it, with the role of each button.
use runique::prelude::Serialize;

use super::{
    rules::{self, Known},
    saved::{Menu, MenuOption},
};
use pages_core::dashboard::shared::{
    page::page_links::query_of,
    writing::translated_texts::{number, text, text_with},
};

/// Discord starts a new row every five buttons.
const BUTTONS_IN_A_ROW: usize = 5;

#[derive(Serialize)]
pub struct Card {
    id: String,
    title: String,
    channel: String,
    message_id: Option<String>,
    mode: String,
    mode_icon: &'static str,
    /// How many of its roles the bot can't give.
    blocked: Option<String>,
    /// Its message is no longer on Discord.
    is_missing: bool,
    description: String,
    color: String,
    button_rows: Vec<Vec<Button>>,
    /// None when what is saved of its buttons can't be read.
    roles: Option<Vec<RoleLine>>,
    edit_href: String,
    copy_href: String,
}

#[derive(Serialize)]
struct Button {
    label: String,
    style: &'static str,
}

#[derive(Serialize)]
struct RoleLine {
    name: String,
    blocker: Option<String>,
    count: Option<String>,
    count_title: String,
    /// The second click of this button, when it isn't the menu's.
    second_click: Option<String>,
}

pub fn card(menu: &Menu, is_missing: bool, known: &Known, here: &str) -> Card {
    let buttons = menu.buttons();
    let shown = buttons.as_deref().unwrap_or_default();
    let mode = rules::menu_mode(menu.button_mode.as_deref());
    let mut blocked: Vec<&str> = shown
        .iter()
        .filter_map(|button| button.role_id.as_deref())
        .filter(|id| known.blocker(id).is_some())
        .collect();
    blocked.sort_unstable();
    blocked.dedup();
    let counts = menu.show_counts == Some(true);
    let drawn: Vec<Button> = shown
        .iter()
        .map(|button| button_of(button, counts, known))
        .collect();
    Card {
        id: menu.id.clone(),
        title: menu.title.clone(),
        channel: known.channel_name(&menu.channel_id),
        message_id: menu.message_id.clone().filter(|id| !id.is_empty()),
        mode: rules::mode_label(mode),
        mode_icon: rules::mode_icon(mode),
        blocked: (!blocked.is_empty()).then(|| {
            text_with(
                "reaction_roles_blocked_summary",
                &[("n", &number(blocked.len() as i64))],
            )
        }),
        is_missing,
        description: menu
            .description
            .clone()
            .filter(|written| !written.is_empty())
            .unwrap_or_else(|| rules::usual_description(mode, shown)),
        color: menu
            .embed_color
            .clone()
            .unwrap_or_else(|| rules::USUAL_COLOR.to_string()),
        button_rows: rows_of(drawn),
        roles: buttons.as_deref().map(|buttons| {
            buttons
                .iter()
                .map(|button| role_line(button, menu, mode, known))
                .collect()
        }),
        edit_href: format!("{here}{}", query_of(&[("edit", &menu.id)])),
        copy_href: format!("{here}{}", query_of(&[("copy", &menu.id)])),
    }
}

fn button_of(button: &MenuOption, counts: bool, known: &Known) -> Button {
    let label = button.label.as_deref().unwrap_or_default();
    let role = button.role_id.as_deref().unwrap_or_default();
    let text = if counts {
        rules::label_with_count(label, known.counts.get(role).copied())
    } else {
        label.to_string()
    };
    let emoji = button.emoji.as_deref().unwrap_or_default();
    Button {
        label: [emoji, &text]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        style: rules::style(button.style.as_deref()),
    }
}

fn rows_of(buttons: Vec<Button>) -> Vec<Vec<Button>> {
    let mut rows: Vec<Vec<Button>> = Vec::new();
    for button in buttons {
        match rows.last_mut() {
            Some(row) if row.len() < BUTTONS_IN_A_ROW => row.push(button),
            _ => rows.push(vec![button]),
        }
    }
    rows
}

fn role_line(button: &MenuOption, menu: &Menu, mode: &str, known: &Known) -> RoleLine {
    let role = button.role_id.as_deref().unwrap_or_default();
    let count = known.counts.get(role).copied();
    let own = button.mode.as_deref().filter(|own| !own.is_empty());
    let differs = own.is_some() && own != menu.button_mode.as_deref() && mode != rules::EXCLUSIVE;
    RoleLine {
        name: known.role_name(role),
        blocker: known.blocker(role),
        count: count.map(number),
        count_title: text_with(
            "reaction_roles_member_count",
            &[("n", &number(count.unwrap_or_default()))],
        ),
        second_click: differs.then(|| {
            if own == Some(rules::ADD_ONLY) {
                text("reaction_roles_button_mode_add_only")
            } else {
                text("reaction_roles_button_mode_toggle")
            }
        }),
    }
}
