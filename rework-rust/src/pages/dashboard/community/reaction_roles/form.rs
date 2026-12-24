//! The dialog that writes a menu: new, from a preset, copied from another, or
//! a published one being changed. `reaction_roles/form.js` keeps it alive.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Map, Value as Json, json};

use super::{
    rules::{self, Known},
    saved::{Menu, NewRole, Preset},
};
use crate::{
    formulaires::reaction_roles::{LONGEST_LABEL, MOST_BUTTONS},
    pages::dashboard::shared::{
        emojis::Emojis,
        form_choices::{Choice, Color},
        translated_texts::{Texts, text, text_with},
    },
};

/// The bot's limit.
const LONGEST_DESCRIPTION: u32 = 1000;
/// The role of a new one that has no color.
const NO_COLOR: &str = "#99aab5";

/// What the dialog starts from.
pub enum Source<'a> {
    Blank,
    /// The preset the bot answered; None when it didn't.
    Preset(Option<&'a Preset>),
    Edited(&'a Menu),
    Copied(&'a Menu),
}

#[derive(Serialize)]
pub struct Form {
    heading: String,
    description: String,
    save: String,
    /// Where it is sent.
    writes: String,
    /// Only a new menu starts from a preset.
    is_new: bool,
    /// Said when the bot didn't give the preset asked.
    preset_failed: bool,
    title: String,
    channel_id: String,
    /// The channel of the published menu: changing it posts the menu again.
    saved_channel_id: String,
    text: String,
    mode: &'static str,
    modes: Vec<ModeCard>,
    show_counts: bool,
    color: Color,
    rows: Vec<Row>,
    /// What a button offers.
    offers: Offers,
    channels: Vec<Choice>,
    /// The roles, what the bot may give and the members of each role, for the script.
    known: String,
    most_buttons: usize,
    longest_description: u32,
}

/// The choices of the fields of a button.
#[derive(Serialize)]
struct Offers {
    styles: Vec<Named>,
    second_clicks: Vec<Named>,
    /// Written once in the page (`shared_options.js`): empty for an added button.
    roles: Vec<Choice>,
    longest_label: usize,
}

/// A button added to the form.
#[derive(Serialize)]
pub struct NewRow {
    row: Row,
    offers: Offers,
    emojis: Emojis,
    text: Texts,
}

/// As `components/forms/choice_cards.html` takes it.
#[derive(Serialize)]
struct ModeCard {
    value: &'static str,
    label: String,
    hints: Vec<String>,
}

#[derive(Serialize)]
struct Named {
    value: &'static str,
    label: String,
}

/// A button of the menu.
#[derive(Serialize)]
struct Row {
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

impl Offers {
    fn of(roles: Vec<Choice>) -> Self {
        let named = |(value, label): &(&'static str, &str)| Named {
            value,
            label: text(label),
        };
        Self {
            styles: rules::STYLES.iter().map(named).collect(),
            second_clicks: [
                ("", "reaction_roles_mode_inherit"),
                (rules::TOGGLE, "reaction_roles_button_mode_toggle"),
                (rules::ADD_ONLY, "reaction_roles_button_mode_add_only"),
            ]
            .iter()
            .map(named)
            .collect(),
            roles,
            longest_label: LONGEST_LABEL,
        }
    }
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
    fn blank(key: &str) -> Self {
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

fn rows_of_menu(menu: &Menu) -> Vec<Row> {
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

fn rows_of_preset(preset: &Preset) -> Vec<Row> {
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

pub fn form(source: &Source, known: &Known, here: &str) -> Form {
    let edited = match source {
        Source::Edited(menu) => Some(*menu),
        _ => None,
    };
    let menu = match source {
        Source::Edited(menu) | Source::Copied(menu) => Some(*menu),
        _ => None,
    };
    let preset = match source {
        Source::Preset(preset) => *preset,
        _ => None,
    };
    let mut rows = match (menu, preset) {
        (Some(menu), _) => rows_of_menu(menu),
        (None, Some(preset)) => rows_of_preset(preset),
        (None, None) => Vec::new(),
    };
    if rows.is_empty() {
        rows.push(Row::blank("0"));
    }
    let title = match source {
        Source::Edited(menu) => menu.title.clone(),
        Source::Copied(menu) => {
            text_with("reaction_roles_duplicate_title", &[("title", &menu.title)])
        }
        _ => preset
            .map(|preset| preset.title.clone())
            .unwrap_or_default(),
    };
    let mode = menu
        .map(|menu| menu.button_mode.as_deref())
        .or(preset.map(|preset| preset.button_mode.as_deref()))
        .flatten();
    Form {
        heading: if edited.is_some() {
            text("reaction_roles_modal_title_edit")
        } else {
            text("reaction_roles_modal_title")
        },
        description: if edited.is_some() {
            text("reaction_roles_modal_desc_edit")
        } else {
            text("reaction_roles_modal_desc")
        },
        save: if edited.is_some() {
            text("reaction_roles_save_confirm")
        } else {
            text("reaction_roles_deploy_confirm")
        },
        writes: match edited {
            Some(menu) => format!("{here}/menus/{}/change", menu.id),
            None => format!("{here}/menus/add"),
        },
        is_new: edited.is_none(),
        preset_failed: matches!(source, Source::Preset(None)),
        title,
        channel_id: menu.map(|menu| menu.channel_id.clone()).unwrap_or_default(),
        saved_channel_id: edited
            .map(|menu| menu.channel_id.clone())
            .unwrap_or_default(),
        text: menu
            .and_then(|menu| menu.description.clone())
            .unwrap_or_default(),
        mode: rules::menu_mode(mode),
        modes: rules::MENU_MODES
            .iter()
            .map(|mode| ModeCard {
                value: mode,
                label: rules::mode_label(mode),
                hints: vec![rules::mode_description(mode)],
            })
            .collect(),
        show_counts: menu.is_some_and(|menu| menu.show_counts == Some(true)),
        color: Color {
            name: "embedColor",
            label: text("reaction_roles_embed_color_title"),
            value: menu
                .and_then(|menu| menu.embed_color.clone())
                .unwrap_or_default(),
            usual: rules::USUAL_COLOR,
        },
        rows,
        offers: Offers::of(
            known
                .roles
                .iter()
                .map(|role| Choice {
                    id: role.id.clone(),
                    name: format!("@{}", role.name),
                })
                .collect(),
        ),
        channels: known.channels.clone(),
        known: known_to_script(known).to_string(),
        most_buttons: MOST_BUTTONS,
        longest_description: LONGEST_DESCRIPTION,
    }
}

fn known_to_script(known: &Known) -> Json {
    let roles: Map<String, Json> = known
        .roles
        .iter()
        .map(|role| {
            (
                role.id.clone(),
                json!({ "name": role.name, "position": role.position }),
            )
        })
        .collect();
    json!({ "roles": roles, "access": known.access, "counts": known.counts })
}
