//! What the form starts from: a saved quest, a template or nothing.
use std::borrow::Cow;

use crate::{
    Answer, Asked, Quest, Reward,
    objectives::{TEMPLATES, Template},
};
use tools::writing::translated_texts::text;

/// What the form starts from.
pub(crate) struct Opening<'a> {
    pub(super) edited: Option<&'a Quest>,
    pub(super) template: Option<&'static Template>,
}

impl<'a> Opening<'a> {
    /// `None` when `asked` opens no form.
    pub fn of(answer: &'a Answer, asked: &Asked) -> Option<Self> {
        let new = asked.new.as_deref();
        let edited = asked.edit.as_deref();
        let edited = edited.and_then(|id| answer.definitions.iter().find(|quest| quest.id == id));
        let template = new.and_then(|key| TEMPLATES.iter().find(|start| start.key == key));
        let opens = edited.is_some() || template.is_some() || new == Some("blank");
        opens.then_some(Self { edited, template })
    }

    pub(super) fn rewards(&self) -> &'a [Reward] {
        self.edited.map_or(&[], |quest| &quest.rewards)
    }

    /// What the quest says, else the text of the template.
    pub(super) fn written(
        &self,
        of_quest: fn(&Quest) -> &str,
        of_template: fn(&Template) -> &'static str,
    ) -> Cow<'a, str> {
        match (self.edited, self.template) {
            (Some(quest), _) => of_quest(quest).into(),
            (None, Some(start)) => text(of_template(start)).into(),
            (None, None) => "".into(),
        }
    }

    /// The number of the quest, else of the template, else `usual`.
    pub(super) fn number(
        &self,
        of_quest: fn(&Quest) -> i64,
        of_template: fn(&Template) -> i64,
        usual: i64,
    ) -> i64 {
        match (self.edited, self.template) {
            (Some(quest), _) => of_quest(quest),
            (None, Some(start)) => of_template(start),
            (None, None) => usual,
        }
    }
}
