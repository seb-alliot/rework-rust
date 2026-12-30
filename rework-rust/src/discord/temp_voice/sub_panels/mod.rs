//! The private messages the panel opens: one for the channel, one for its members, one for
//! its ownership.
pub mod channel;
pub mod choosing;
pub mod kept;
pub mod member_card;
pub mod members;
pub mod ownership;

use runique::translation::Lang;

use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};

use crate::{
    clicks::click::Click,
    panel::{
        buttons::button,
        icons::{self, LOCK},
    },
    texts::{panel, panel_with},
};
use guild_temp_voice::acting::Role;

pub const NEUTRAL: u32 = 0x94_9ba4;
/// What asks for an answer stands out among the notices.
pub const ACCENT: u32 = 0x58_65f2;

/// The three doors of the panel, where « Back » leads too.
#[derive(Clone, Copy)]
pub enum Tab {
    Channel,
    Members,
    Ownership,
}

impl Tab {
    fn way_back(self, lang: Lang) -> Component {
        let (action, name) = match self {
            Self::Channel => ("salon", "tab_channel"),
            Self::Members => ("membres", "tab_members"),
            Self::Ownership => ("propriete", "tab_ownership"),
        };
        let label = panel_with(lang, "btn_back", &[("tab", &panel(lang, name))]);
        let button = button(Style::Secondary, action, label).with_emoji(icons::BACK);
        Component::buttons(vec![button])
    }
}

/// What a private message shows.
pub struct Screen {
    pub embeds: Vec<Embed>,
    pub rows: Vec<Component>,
    /// One of the three doors: there is nowhere to go back to.
    pub is_door: bool,
}

impl Screen {
    pub fn door(embeds: Vec<Embed>, rows: Vec<Component>) -> Self {
        Self {
            embeds,
            rows,
            is_door: true,
        }
    }

    /// One level under a door.
    pub fn under(embeds: Vec<Embed>, rows: Vec<Component>) -> Self {
        Self {
            is_door: false,
            ..Self::door(embeds, rows)
        }
    }

    pub fn notice(text: impl Into<String>) -> Self {
        Self::under(vec![notice(text)], Vec::new())
    }

    /// Its rows, then the way back to `tab` when there is one and room for it.
    pub fn rows_with_way_back(&mut self, tab: Option<Tab>, lang: Lang) -> Vec<Component> {
        const MOST_ROWS: usize = 5;

        let mut rows = std::mem::take(&mut self.rows);
        if let Some(tab) = tab.filter(|_| !self.is_door && rows.len() < MOST_ROWS) {
            rows.push(tab.way_back(lang));
        }
        rows
    }
}

/// A sentence, always in an embed: Discord never lets a plain text take the place of
/// containers.
pub fn notice(text: impl Into<String>) -> Embed {
    Embed {
        description: Some(text.into()),
        color: NEUTRAL,
        ..Embed::default()
    }
}

/// Tells the staff they aren't at home, and what the administrators kept for themselves.
fn notice_to_staff(click: &Click<'_>) -> Vec<Embed> {
    if click.role != Role::Moderator {
        return Vec::new();
    }
    let lang = click.around.lang;
    let mut text = panel_with(lang, "mod_notice", &[("owner", &click.open.owner_id)]);
    if let Some(kept) = click.settings.staff_rights.for_admins_only(lang) {
        text.push_str("\n\n");
        text.push_str(&click.icons.before(LOCK, &kept));
    }
    vec![notice(text)]
}

/// Greyed when the click would be refused.
fn if_allowed<E>(button: Button, allowed: &Result<(), E>) -> Button {
    if allowed.is_err() {
        button.disabled(true)
    } else {
        button
    }
}
