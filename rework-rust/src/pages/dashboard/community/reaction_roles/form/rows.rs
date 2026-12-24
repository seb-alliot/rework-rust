//! The lines of a menu: a role, its emoji, its label.
use runique::prelude::{Serialize, serde_json::json};

use super::{NO_COLOR, Offers};
use crate::{
    rules,
    saved::{Menu, NewRole, Preset},
};
use pages_core::dashboard::shared::{
    discord::emojis::Emojis,
    writing::translated_texts::{Texts, text_with},
};

/// A button added to the form.
#[derive(Serialize)]
pub struct NewRow {
    row: Row,
    offers: Offers,
    emojis: Emojis,
    text: Texts,
}

/// A button of the menu.
#[derive(Serialize)]
pub(super) struct Row {
    /// Tells its fields from those of the other rows.
    key: String,
    emoji: String,
    label: String,
    role_id: String,
    new_role: Option<Proposed>,
    /// Empty when it follows the menu.
    mode: &'static str,
    style: &'static str,
}

/// A role a preset proposes: made when the menu is published.
#[derive(Serialize)]
struct Proposed {
    chip: String,
    color: String,
    /// What is sent of it.
    sent: String,
}

impl NewRow {
    pub fn at(at: usize, emojis: Emojis, text: Texts) -> Self {
        Self {
            row: Row::blank(&at.to_string()),
            offers: Offers::of(Vec::new()),
            emojis,
            text,
        }
    }
}

impl Row {
    pub(super) fn blank(key: &str) -> Self {
        Self {
            key: key.to_string(),
            emoji: String::new(),
            label: String::new(),
            role_id: String::new(),
            new_role: None,
            mode: "",
            style: rules::STYLES[0].0,
        }
    }
}

fn proposed(role: &NewRole) -> Proposed {
    Proposed {
        chip: text_with("reaction_roles_new_role_chip", &[("name", &role.name)]),
        color: role
            .color
            .map_or_else(|| NO_COLOR.to_string(), |color| format!("#{color:06x}")),
        sent: json!(role).to_string(),
    }
}

pub(super) fn rows_of_menu(menu: &Menu) -> Vec<Row> {
    let buttons = menu.buttons().unwrap_or_default();
    let rows = buttons.iter().enumerate().map(|(at, button)| Row {
        key: at.to_string(),
        emoji: button.emoji.clone().unwrap_or_default(),
        label: button.label.clone().unwrap_or_default(),
        role_id: button.role_id.clone().unwrap_or_default(),
        new_role: None,
        mode: rules::own_mode(button.mode.as_deref()).unwrap_or_default(),
        style: rules::style(button.style.as_deref()),
    });
    rows.collect()
}

pub(super) fn rows_of_preset(preset: &Preset) -> Vec<Row> {
    let rows = preset.options.iter().enumerate().map(|(at, option)| Row {
        label: option.label.clone(),
        role_id: option.role_id.clone(),
        new_role: option
            .new_role
            .as_ref()
            .filter(|_| option.role_id.is_empty())
            .map(proposed),
        ..Row::blank(&at.to_string())
    });
    rows.collect()
}
