//! The dungeons: bosses of the bestiary fought in a row, without a rest.
mod bot_answers;
mod cards;
mod form;

use runique::prelude::*;

use super::{
    Asked, Known,
    prizes::{names_of, only_if, saved_items},
    titles::{Title, saved_titles},
};
use bot_answers::Answer;
use cards::Card;
use dashboard_frame::{
    economy::game_items::Item,
    visit::{member_visit::Visit, server_choices},
};
use form::Form;
use guild_economy::adventure::dungeons;
use tools::{answers::route_answers::read_answer, forms::form_choices::Choice};

#[derive(Serialize)]
pub struct DungeonsTab<'a> {
    dungeons: Vec<Card<'a>>,
    /// There is no dungeon without one.
    has_bosses: bool,
    may_add: bool,
    form: Option<Form<'a>>,
}

/// What this tab reads.
pub struct Read {
    answer: Answer,
    roles: Vec<Choice>,
    /// The next two for the form only.
    items: Vec<Item>,
    titles: Vec<Title>,
}

impl Read {
    pub async fn of(visit: &Visit, asked: &Asked) -> Option<Self> {
        let is_writing = asked.is_writing();
        let (answer, roles, items, titles) = tokio::join!(
            read_answer(dungeons::read(
                visit.engine(),
                visit.member.clone(),
                visit.request_to("/economy/dungeons")
            )),
            server_choices::roles(visit),
            only_if(is_writing, saved_items(visit)),
            only_if(is_writing, saved_titles(visit)),
        );
        Some(Self {
            answer: answer?,
            roles: roles.unwrap_or_default(),
            items,
            titles,
        })
    }

    fn may_add(&self, known: &Known) -> bool {
        let has_room = self.answer.dungeons.len() < self.answer.limits.dungeons_max;
        known.may_manage && has_room && !self.answer.bosses.is_empty()
    }

    /// The one the address asks for.
    pub fn form<'a>(&'a self, known: &Known) -> Option<Form<'a>> {
        let edited = known
            .asked
            .edit
            .as_deref()
            .filter(|_| known.may_manage)
            .and_then(|id| self.answer.dungeons.iter().find(|dungeon| dungeon.id == id));
        let is_written = edited.is_some() || (known.asked.new.is_some() && self.may_add(known));
        is_written.then(|| Form::of(edited, self, known))
    }
}

impl<'a> DungeonsTab<'a> {
    pub fn of(read: &'a Read, known: &Known) -> Self {
        let roles = names_of(&read.roles);
        let answer = &read.answer;
        Self {
            dungeons: answer
                .dungeons
                .iter()
                .map(|dungeon| Card::of(dungeon, &roles, known))
                .collect(),
            has_bosses: !answer.bosses.is_empty(),
            may_add: read.may_add(known),
            form: read.form(known),
        }
    }
}
