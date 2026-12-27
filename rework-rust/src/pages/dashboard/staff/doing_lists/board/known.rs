//! What a board looks up in a list: its steps, its cards and what blocks them.
use std::collections::HashMap;

use crate::{
    kinds::is_block,
    saved::{BoardAnswer, Card, Link, Step},
};

/// The steps of a list in their order, and what its cards say of one another.
pub struct Known<'a> {
    pub key: &'a str,
    pub steps: Vec<&'a Step>,
    pub cards: &'a [Card],
    pub links: &'a [Link],
    by_id: HashMap<&'a str, &'a Card>,
    /// The cards under each parent, in the order of the answer.
    children: HashMap<&'a str, Vec<&'a Card>>,
}

impl<'a> Known<'a> {
    pub fn of(answer: &'a BoardAnswer, key: &'a str) -> Self {
        let mut steps: Vec<&Step> = answer.columns.iter().collect();
        steps.sort_by_key(|step| step.position);
        let mut by_id = HashMap::with_capacity(answer.items.len());
        let mut children = HashMap::<_, Vec<_>>::new();
        for card in &answer.items {
            by_id.insert(card.id.as_str(), card);
            if let Some(parent) = &card.parent_id {
                children.entry(parent.as_str()).or_default().push(card);
            }
        }
        Self {
            by_id,
            children,
            key,
            steps,
            cards: &answer.items,
            links: &answer.links,
        }
    }

    /// `BOUT-12`.
    pub fn key_of(&self, card: &Card) -> String {
        format!("{}-{}", self.key, card.number)
    }

    pub fn step(&self, id: &str) -> Option<&'a Step> {
        self.steps.iter().copied().find(|step| step.id == id)
    }

    pub fn is_done(&self, card: &Card) -> bool {
        self.step(&card.column_id).is_some_and(|step| step.is_done)
    }

    pub fn card(&self, id: &str) -> Option<&'a Card> {
        self.by_id.get(id).copied()
    }

    pub fn children_of(&self, id: &str) -> &[&'a Card] {
        self.children.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn cards_in(&self, step: &Step) -> Vec<&'a Card> {
        let mut cards: Vec<&Card> = self
            .cards
            .iter()
            .filter(|card| card.column_id == step.id)
            .collect();
        cards.sort_by_key(|card| card.position);
        cards
    }

    /// The keys of the cards that block this one and aren't done.
    pub(super) fn blockers_of(&self, id: &str) -> Vec<&'a str> {
        self.links
            .iter()
            .filter(|link| is_block(&link.kind) && link.to.id == id && !link.from.done)
            .map(|link| link.from.key.as_str())
            .collect()
    }
}
