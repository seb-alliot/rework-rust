//! The cards linked to the one opened, and those found to link.
use runique::prelude::*;

use super::choices::Named;
use crate::{
    board::Known,
    kinds::{Kind, link_label},
    saved::{Card, Reference},
};
use pages_core::dashboard::shared::{
    page::page_links::query_of, writing::translated_texts::text_with,
};

/// How much of a title a choice of parent shows.
pub(super) const TITLE_SHOWN: usize = 60;

#[derive(Serialize)]
pub(super) struct ShownLink {
    /// `bloque`, `est bloquée par`…
    pub(super) label: String,
    other: Named,
    /// Where it is removed.
    address: String,
    /// `Retirer le lien vers {key}`.
    remove_label: String,
}

/// A card a link can be tied to: a button of the form of the links.
#[derive(Serialize)]
pub struct Found {
    pub(super) id: String,
    key: String,
    pub(super) kind: Kind,
    pub(super) title: String,
}

impl Found {
    pub fn of(card: &Reference) -> Self {
        Self {
            id: card.id.clone(),
            key: card.key.clone(),
            kind: Kind::of(&card.kind),
            title: card.title.clone(),
        }
    }
}

/// The links of the card, seen from it: what it does to the card at the other
/// end, or what that one does to it.
pub(super) fn links_of(known: &Known, card: &Card, address: &str, lists: &str) -> Vec<ShownLink> {
    let named = |other: &Reference| Named {
        key: other.key.clone(),
        kind: Kind::of(&other.kind),
        title: other.title.clone(),
        is_done: other.done,
        id: known.card(&other.id).map(|local| local.id.clone()),
        href: format!(
            "{lists}/{}{}",
            other.list_id,
            query_of(&[("card", &other.id)])
        ),
        step: String::new(),
    };
    known
        .links
        .iter()
        .filter(|link| link.from.id == card.id || link.to.id == card.id)
        .map(|link| {
            let is_outward = link.from.id == card.id;
            let other = if is_outward { &link.to } else { &link.from };
            ShownLink {
                label: link_label(&link.kind, !is_outward),
                remove_label: text_with("dl_link_remove", &[("key", &other.key)]),
                address: format!("{address}/links/{}/delete", link.id),
                other: named(other),
            }
        })
        .collect()
}
