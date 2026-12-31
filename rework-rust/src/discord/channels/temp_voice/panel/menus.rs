//! The menus of the panels.
use runique::translation::Lang;

use base_discord::{
    requests::messages::{
        components::Component,
        menus::{Asked, Choice, Menu},
    },
    server_content::emojis::PartialEmoji,
};
use base_writing::sent_values::{cut_text, length};
use guild_temp_voice::{
    acting::{StaffRight, StaffRights},
    rights::Visibility,
    writing::{EVERYONE_EMOJI, INHERITED, WriteMode},
};

use super::{
    PREFIX,
    icons::{self, Icons},
    people::Person,
    state::State,
};
use crate::texts::{panel, panel_with};

/// Discord takes no more in a menu.
pub const MOST_CHOICES: usize = 25;
/// Nor in the text of a choice, or the line under it.
const LONGEST_CHOICE: usize = 100;

fn asked(action: &str, placeholder: String) -> Asked {
    Asked::one(format!("{PREFIX}{action}"), placeholder)
}

pub fn visibility(state: &State, is_active: bool, icons: &Icons, lang: Lang) -> Component {
    let choices = Visibility::ALL.iter().map(|seen| Choice {
        label: seen.label(lang),
        value: seen.name().to_string(),
        description: Some(seen.description(lang)),
        emoji: PartialEmoji::written(&icons.draw(icons::of_visibility(*seen))),
        is_chosen: *seen == state.visibility,
    });
    let asked = Asked {
        disabled: !is_active,
        ..asked("visibility_select", panel(lang, "visibility_placeholder"))
    };
    Component::menu(Menu::of_choices(asked, choices.collect()))
}

pub fn write_mode(state: &State, is_active: bool, icons: &Icons, lang: Lang) -> Component {
    // Discord shows the choice in place of the question: each says what it is about.
    let label = |mode: &str| panel_with(lang, "mode_option", &[("mode", mode)]);
    let emoji = |mode: WriteMode| match mode {
        WriteMode::Everyone => EVERYONE_EMOJI.to_string(),
        _ => icons.draw(icons::of_mode(mode)),
    };
    let mut choices: Vec<Choice> = WriteMode::ALL
        .iter()
        .map(|mode| Choice {
            label: label(&mode.label(lang)),
            value: mode.name().to_string(),
            description: Some(mode.description(lang)),
            emoji: PartialEmoji::written(&emoji(*mode)),
            is_chosen: *mode == state.write_mode,
        })
        .collect();
    choices.push(Choice {
        label: label(&panel(lang, "mode_inherit_label")),
        value: INHERITED.to_string(),
        description: Some(panel(lang, "mode_inherit_desc")),
        emoji: PartialEmoji::written(&icons.draw(icons::SETTINGS)),
        is_chosen: false,
    });
    let mode = state.write_mode.label(lang);
    let placeholder = panel_with(lang, "mode_placeholder", &[("mode", &mode)]);
    let asked = Asked {
        disabled: !is_active,
        ..asked("mode_select", placeholder)
    };
    Component::menu(Menu::of_choices(asked, choices))
}

/// The settings a member keeps. Their texts have their own emojis.
pub fn own_settings(lang: Lang) -> Component {
    let choices = ["save", "apply", "forget"].map(|choice| {
        let description = panel(lang, &format!("saved_{choice}_desc"));
        Choice {
            label: panel(lang, &format!("saved_{choice}")),
            value: choice.to_string(),
            description: Some(shortened(description)),
            ..Choice::default()
        }
    });
    let asked = asked("saved_select", panel(lang, "saved_placeholder"));
    Component::menu(Menu::of_choices(asked, choices.into()))
}

fn shortened(text: String) -> String {
    if length(&text) <= LONGEST_CHOICE {
        return text;
    }
    format!("{}…", cut_text(&text, LONGEST_CHOICE - 1))
}

/// The first of `people`, who must be someone: Discord refuses a menu without a choice.
pub fn people(asked: Asked, people: &[Person]) -> Component {
    let choices = people.iter().take(MOST_CHOICES).map(|person| Choice {
        label: cut_text(&person.name, LONGEST_CHOICE).to_string(),
        value: person.id.clone(),
        ..Choice::default()
    });
    Component::menu(Menu::of_choices(asked, choices.collect()))
}

/// Those in voice, to open the card of one of them; `None` when nobody is.
pub fn present(listed: &[Person], lang: Lang) -> Option<Component> {
    let name = match listed.len() {
        0 => return None,
        1 => "members_placeholder_one",
        _ => "members_placeholder_many",
    };
    let count = listed.len().to_string();
    let placeholder = panel_with(lang, name, &[("count", &count)]);
    Some(people(asked("membre_ici", placeholder), listed))
}

/// What the menu calls the rights of the staff. Panels already open send these names.
const STAFF_RIGHTS: [(StaffRight, &str); 7] = [
    (StaffRight::Rename, "renommer"),
    (StaffRight::Limit, "limite"),
    (StaffRight::Lock, "verrouiller"),
    (StaffRight::ChangeWriteMode, "modeEcriture"),
    (StaffRight::Reserve, "reserver"),
    (StaffRight::KickOrBan, "expulserBannir"),
    (StaffRight::Transfer, "transferer"),
];

/// What the staff may do, chosen by an administrator: nothing at all is a choice too.
pub fn staff_rights(rights: &StaffRights, lang: Lang) -> Component {
    let is_given = |right: StaffRight| !rights.are_for_admins(right);
    let choices = STAFF_RIGHTS.map(|(right, name)| {
        let description = if is_given(right) {
            "mod_allowed"
        } else {
            "mod_admins_only"
        };
        Choice {
            label: right.title(lang),
            value: name.to_string(),
            description: Some(panel(lang, description)),
            emoji: None,
            is_chosen: is_given(right),
        }
    });
    let given = choices.iter().filter(|choice| choice.is_chosen).count();
    let name = if given > 1 {
        "mod_placeholder_many"
    } else {
        "mod_placeholder_one"
    };
    let (open, total) = (given.to_string(), STAFF_RIGHTS.len().to_string());
    let placeholder = panel_with(lang, name, &[("open", &open), ("total", &total)]);
    let asked = Asked {
        least: 0,
        most: STAFF_RIGHTS.len() as u8,
        ..asked("reglages_mod", placeholder)
    };
    Component::menu(Menu::of_choices(asked, choices.into()))
}

/// The rights ticked in [`staff_rights`].
pub fn chosen_rights(values: &[String]) -> Vec<StaffRight> {
    let is_ticked = |name: &str| values.iter().any(|value| value == name);
    let ticked = STAFF_RIGHTS.iter().filter(|(_, name)| is_ticked(name));
    ticked.map(|(right, _)| *right).collect()
}
