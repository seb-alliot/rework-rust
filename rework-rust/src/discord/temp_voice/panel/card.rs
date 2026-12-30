//! The state of a channel: an embed with its values as fields, or the same around a
//! picture of them.
use runique::{prelude::Utc, translation::Lang};

use base_bot::told::temp_voice::ShownValue;
use base_discord::requests::messages::Embed;
use base_writing::format::iso_date;

use super::{
    icons::{self, Icons},
    state::State,
};
use crate::texts::{panel, panel_with};

pub const OPEN_COLOUR: u32 = 0x57_f287;
pub const LOCKED_COLOUR: u32 = 0xed_4245;

pub fn lock_label(is_locked: bool, lang: Lang) -> String {
    panel(
        lang,
        if is_locked {
            "state_locked"
        } else {
            "state_open"
        },
    )
}

fn seats_in_words(state: &State, lang: Lang) -> String {
    let free = |name: &str, count: usize| {
        let count = count.to_string();
        panel_with(lang, name, &[("count", &count)])
    };
    match state.seats_left() {
        None => panel(lang, "slots_unlimited"),
        Some(0) => panel(lang, "slots_full"),
        Some(1) => free("slots_free_one", 1),
        Some(count) => free("slots_free", count),
    }
}

/// All but the values.
pub fn outline(state: &State, icons: &Icons, lang: Lang) -> Embed {
    let lock = lock_label(state.is_locked, lang);
    let title = format!("{lock} · {}", seats_in_words(state, lang));
    // Discord shows no mention in a title.
    let owner = panel_with(lang, "card_owner", &[("owner", &state.owner_id)]);
    Embed {
        title: icons.before(icons::of_lock(state.is_locked), &title),
        description: Some(icons.before(icons::VOICE, &owner)),
        color: if state.is_locked {
            LOCKED_COLOUR
        } else {
            OPEN_COLOUR
        },
        footer: Some(panel(lang, "card_footer")),
        timestamp: iso_date(&Utc::now().naive_utc()),
        ..Embed::default()
    }
}

/// The values, in their order. `reserved` is how the role it is reserved for is written,
/// if any.
pub fn values(state: &State, reserved: Option<String>, lang: Lang) -> Vec<ShownValue> {
    let seats = match state.seats {
        0 => "∞".to_string(),
        seats => seats.to_string(),
    };
    let values = [
        (
            "status",
            icons::of_lock(state.is_locked),
            lock_label(state.is_locked, lang),
        ),
        (
            "slots",
            icons::PROFILE,
            format!("{} / {seats}", state.occupants),
        ),
        (
            "visibility",
            icons::of_visibility(state.visibility),
            state.visibility.label(lang),
        ),
        (
            "chat",
            icons::of_mode(state.write_mode),
            state.write_mode.label(lang),
        ),
        ("allowed", icons::CHECK, state.trusted.to_string()),
        ("blocked", icons::BAN, state.banned.to_string()),
        (
            "reserved",
            icons::SHIELD,
            reserved.unwrap_or_else(|| panel(lang, "reserved_no")),
        ),
    ];
    let values = values.into_iter().map(|(field, icon, value)| ShownValue {
        label: panel(lang, &format!("field_{field}")),
        value,
        icon,
    });
    values.collect()
}

pub fn with_fields(state: &State, icons: &Icons, lang: Lang) -> Embed {
    let role = state.reserved_for.as_ref().map(|id| format!("<@&{id}>"));
    let fields = values(state, role, lang).into_iter();
    let fields = fields.map(|shown| {
        let value = icons.before(shown.icon, &shown.value);
        (shown.label, value, true)
    });
    Embed {
        fields: fields.collect(),
        ..outline(state, icons, lang)
    }
}
