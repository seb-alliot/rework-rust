//! What the public panel offers. Everyone sees the same message: who may do what is only
//! told apart at the click.
use runique::translation::Lang;

use base_discord::requests::messages::components::{Component, Style};
use guild_temp_voice::requests::RequestSettings;

use super::{
    buttons::{self, button},
    icons::{self, Icons},
    menus,
    people::Person,
    state::State,
};
use crate::texts::panel;

fn may_ask(state: &State, requests: &RequestSettings) -> bool {
    requests.may_be_asked(state.is_locked, state.reserved_for.is_some())
}

/// The three doors, and asking to enter once the channel is closed.
pub fn doors(
    state: &State,
    requests: &RequestSettings,
    icons: &Icons,
    lang: Lang,
) -> Vec<Component> {
    let door = |action: &str, tab: &str, icon: &str| {
        let label = panel(lang, &format!("tab_{tab}"));
        button(Style::Secondary, action, label).with_emoji(&icons.draw(icon))
    };
    let mut row = vec![
        door("salon", "channel", icons::SETTINGS),
        door("membres", "members", icons::PROFILE),
        door("propriete", "ownership", icons::CROWN),
    ];
    if may_ask(state, requests) {
        row.push(buttons::ask_access(icons, lang));
    }
    vec![Component::buttons(row)]
}

/// Everything on the message itself, five rows at the most.
pub fn flat(
    state: &State,
    requests: &RequestSettings,
    present: &[Person],
    icons: &Icons,
    lang: Lang,
) -> Vec<Component> {
    let mut actions = vec![
        buttons::lock(state, icons, lang),
        buttons::limit(state, icons, lang),
        buttons::rename(state, lang),
        buttons::reserve(buttons::reserve_label(state, lang), icons),
    ];
    if may_ask(state, requests) {
        actions.push(buttons::ask_access(icons, lang));
    }
    let ownership = panel(lang, "tab_ownership");
    let settings = panel(lang, "btn_settings");
    let others = vec![
        button(Style::Secondary, "propriete", ownership).with_emoji(&icons.draw(icons::CROWN)),
        buttons::status(lang),
        button(Style::Secondary, "reglages", settings).with_emoji(&icons.draw(icons::SETTINGS)),
    ];
    let mut rows = vec![
        Component::buttons(actions),
        Component::buttons(others),
        menus::write_mode(state, true, icons, lang),
        menus::visibility(state, true, icons, lang),
    ];
    rows.extend(menus::present(present, lang));
    rows
}
