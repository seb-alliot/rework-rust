//! The dialog that writes a menu: new, from a preset, copied from another, or
//! a published one being changed. `reaction_roles/form.js` keeps it alive.
mod rows;

use runique::prelude::{
    Serialize,
    serde_json::{Map, Value as Json, json},
};

use super::{
    rules::{self, Known},
    saved::{Menu, Preset},
};
use guild_reaction_roles::formulaires::{LONGEST_LABEL, MOST_BUTTONS};
use pages_core::dashboard::shared::{
    forms::{
        form_choices::{Choice, Color},
        shown_choices::ChoiceCard,
    },
    writing::translated_texts::{text, text_with},
};
use rows::{Row, rows_of_menu, rows_of_preset};

pub use rows::NewRow;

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
    modes: Vec<ChoiceCard>,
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

#[derive(Serialize)]
struct Named {
    value: &'static str,
    label: String,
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
            .map(|mode| ChoiceCard {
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
