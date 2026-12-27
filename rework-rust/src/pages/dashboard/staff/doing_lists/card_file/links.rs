//! The cards linked to the one opened, and those found to link.
use std::borrow::Cow;

use runique::prelude::*;

use super::choices::Named;
use crate::{
    board::Known,
    kinds::{Kind, link_label},
    saved::{Card, Reference},
};
use tools::{page::page_links::query_of, writing::translated_texts::text_with};

/// How much of a title a choice of parent shows.
pub(super) const TITLE_SHOWN: usize = 60;

#[derive(Serialize)]
pub(super) struct ShownLink<'a> {
    /// `bloque`, `est bloquée par`…
    pub(super) label: String,
    other: Named<'a>,
    /// Where it is removed.
    address: String,
    /// `Retirer le lien vers {key}`.
    remove_label: String,
}

/// A card a link can be tied to: a button of the form of the links.
#[derive(Serialize)]
pub struct Found<'a> {
    pub(super) id: &'a str,
    key: &'a str,
    pub(super) kind: Kind,
    pub(super) title: &'a str,
}

impl<'a> Found<'a> {
    pub fn of(card: &'a Reference) -> Self {
        Self {
            id: &card.id,
            key: &card.key,
            kind: Kind::of(&card.kind),
            title: &card.title,
        }
    }
}

/// The links of the card, seen from it: what it does to the card at the other
/// end, or what that one does to it.
pub(super) fn links_of<'a>(
    known: &Known<'a>,
    card: &Card,
    address: &str,
    lists: &str,
) -> Vec<ShownLink<'a>> {
    let named = |other: &'a Reference| Named {
        key: Cow::Borrowed(&other.key),
        kind: Kind::of(&other.kind),
        title: &other.title,
        is_done: other.done,
        id: known.card(&other.id).map(|local| local.id.as_str()),
        href: format!(
            "{lists}/{}{}",
            other.list_id,
            query_of(&[("card", &other.id)])
        ),
        step: "",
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
