//! The buttons the public panel and the private ones share.
use runique::translation::Lang;

use base_discord::requests::messages::components::{Button, Style};
use guild_temp_voice::renaming::Quota;

use super::{
    PREFIX,
    card::lock_label,
    icons::{self, Icons},
    state::State,
};
use crate::texts::{panel, panel_with};

/// `action` is what the click is read by, with its target if it has one.
pub fn button(style: Style, action: &str, label: impl Into<String>) -> Button {
    Button::new(style, format!("{PREFIX}{action}"), label)
}

/// Says the state, and changes it.
pub fn lock(state: &State, icons: &Icons, lang: Lang) -> Button {
    let style = if state.is_locked {
        Style::Danger
    } else {
        Style::Success
    };
    button(style, "bascule_verrou", lock_label(state.is_locked, lang))
        .with_emoji(&icons.draw(icons::of_lock(state.is_locked)))
}

pub fn limit(state: &State, icons: &Icons, lang: Lang) -> Button {
    let value = match state.seats {
        0 => panel(lang, "limit_unlimited"),
        seats => seats.to_string(),
    };
    let label = panel_with(lang, "btn_limit", &[("value", &value)]);
    button(Style::Primary, "limit", label).with_emoji(&icons.draw(icons::PROFILE))
}

/// Its text has its own emoji.
pub fn rename(state: &State, lang: Lang) -> Button {
    let is_used_up = matches!(state.renames, Quota::NoneUntil(_));
    let label = state.renames.label(state.read_at, lang);
    button(Style::Primary, "rename", label).disabled(is_used_up)
}

/// Its text has its own emoji.
pub fn status(lang: Lang) -> Button {
    button(Style::Secondary, "status", panel(lang, "btn_status"))
}

pub fn reserve(label: String, icons: &Icons) -> Button {
    button(Style::Secondary, "reserve", label).with_emoji(&icons.draw(icons::SHIELD))
}

/// The text of [`reserve`] that names no role: everyone sees the same public panel.
pub fn reserve_label(state: &State, lang: Lang) -> String {
    let is_reserved = state.reserved_for.is_some();
    let value = panel(lang, if is_reserved { "yes" } else { "no" });
    panel_with(lang, "btn_reserved", &[("value", &value)])
}

pub fn ask_access(icons: &Icons, lang: Lang) -> Button {
    let label = panel(lang, "btn_request_access");
    button(Style::Primary, "demander", label).with_emoji(&icons.draw(icons::UNLOCK))
}
