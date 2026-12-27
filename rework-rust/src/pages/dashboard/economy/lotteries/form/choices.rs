//! What the form and its lines offer to pick from.
use runique::prelude::*;
use std::borrow::Cow;

use super::{
    limits::{LIMITS, Limits},
    rows::{Kind, items, offer_kinds, prize_kinds},
};
use crate::{answer::Item, labels::Labels};
use tools::{
    discord::emojis::Emojis,
    forms::form_choices::Choice,
    writing::translated_texts::{text, text_with},
};

/// The mark `AssignableRoles` puts on a role the bot can't give.
const WARNING: &str = "⚠ ";

const BUTTON_STYLES: [(&str, &str); 5] = [
    ("", "reaction_roles_embed_color_reset"),
    ("secondary", "reaction_roles_style_secondary_label"),
    ("primary", "reaction_roles_style_primary_label"),
    ("success", "reaction_roles_style_success_label"),
    ("danger", "reaction_roles_style_danger_label"),
];

/// As `forms/searchable_select.html` takes it.
#[derive(Serialize)]
pub(super) struct Named<'a> {
    pub(super) id: &'a str,
    pub(super) name: Cow<'a, str>,
}

/// `channels`, with the `saved` one when Discord doesn't list it: the form would
/// otherwise erase it when it is saved.
pub(super) fn keeping<'a>(channels: &'a [Choice], saved: Option<&'a str>) -> Vec<Named<'a>> {
    let gone = saved.filter(|id| !channels.iter().any(|channel| channel.id == *id));
    channels
        .iter()
        .map(|channel| (channel.id.as_str(), channel.name.as_str()))
        .chain(gone.map(|id| (id, id.trim())))
        .map(|(id, name)| Named {
            id,
            name: name.into(),
        })
        .collect()
}

/// What a line of the offers or of the prizes is drawn from: in the form, and alone
/// when one more is asked for.
#[derive(Serialize)]
pub struct LineChoices<'a> {
    is_open: bool,
    /// Where a new line of its lists is asked for: `{adds}/offers/line`.
    adds: &'a str,
    offer_kinds: [Kind; 4],
    prize_kinds: [Kind; 4],
    items: Vec<Named<'a>>,
    pub(super) prize_roles: Vec<Choice>,
    places: Places,
    button_styles: [Named<'static>; 5],
    emojis: Emojis,
    limits: Limits,
}

/// The server and its page.
pub struct Around<'a> {
    pub items: &'a [Item],
    pub labels: &'a Labels<'a>,
    /// Of the page.
    pub address: &'a str,
    pub guild_id: &'a str,
}

impl<'a> LineChoices<'a> {
    /// `items_held` and `roles_held`: by the lines, offered even if they are gone.
    pub fn of(
        around: &Around<'a>,
        is_open: bool,
        items_held: impl Iterator<Item = &'a str>,
        roles_held: &[&str],
    ) -> Self {
        Self {
            is_open,
            adds: around.address,
            offer_kinds: offer_kinds(around.labels),
            prize_kinds: prize_kinds(around.labels),
            items: items(around.items, items_held),
            prize_roles: role_choices(around.labels, roles_held),
            places: Places::written(),
            button_styles: BUTTON_STYLES.map(|(id, name)| Named {
                id,
                name: text(name).into(),
            }),
            emojis: Emojis::of(around.guild_id),
            limits: LIMITS,
        }
    }

    /// The kind of offer or of prize `id`.
    pub fn kind(&self, is_offer: bool, id: &str) -> Option<&Kind> {
        let kinds = if is_offer {
            &self.offer_kinds
        } else {
            &self.prize_kinds
        };
        kinds.iter().find(|kind| kind.id == id)
    }
}

/// Without the mark of those the bot can't give: the form says why under the one picked.
fn role_choices(labels: &Labels, held: &[&str]) -> Vec<Choice> {
    let mut choices = labels.roles.choices(held);
    for choice in &mut choices {
        if choice.name.starts_with(WARNING) {
            choice.name.drain(..WARNING.len());
        }
    }
    choices
}

/// What names a line of a list, `{n}` being its place.
#[derive(Serialize)]
struct Places {
    offer_remove: String,
    prize: String,
    prize_up: String,
    prize_down: String,
    prize_remove: String,
}

impl Places {
    fn written() -> Self {
        Self {
            offer_remove: text_with("lot_offer_remove", &[("index", "{n}")]),
            prize: text_with("lot_prize_rank", &[("rank", "{n}")]),
            prize_up: text_with("lot_prize_up", &[("rank", "{n}")]),
            prize_down: text_with("lot_prize_down", &[("rank", "{n}")]),
            prize_remove: text_with("lot_prize_remove", &[("rank", "{n}")]),
        }
    }
}
