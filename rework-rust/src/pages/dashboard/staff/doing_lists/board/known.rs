//! What a board looks up in a list: its steps, its cards and what blocks them.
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
}

impl<'a> Known<'a> {
    pub fn of(answer: &'a BoardAnswer, key: &'a str) -> Self {
        let mut steps: Vec<&Step> = answer.columns.iter().collect();
        steps.sort_by_key(|step| step.position);
        Self {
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
        self.cards.iter().find(|card| card.id == id)
    }

    pub fn children_of(&self, id: &str) -> Vec<&'a Card> {
        let under = |card: &&Card| card.parent_id.as_deref() == Some(id);
        self.cards.iter().filter(under).collect()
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
