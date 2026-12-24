//! The dungeons: bosses of the bestiary fought in a row, without a rest.
mod bot_answers;
mod cards;
mod form;

use runique::prelude::*;

use super::Known;
use bot_answers::Answer;
use cards::Card;
use form::Form;
use guild_economy::adventure::dungeons;
use pages_core::dashboard::shared::{answers::route_answers::read_answer, forms::form_choices};

#[derive(Serialize)]
pub struct DungeonsTab {
    dungeons: Vec<Card>,
    /// There is no dungeon without one.
    has_bosses: bool,
    may_add: bool,
    form: Option<Form>,
}

impl DungeonsTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let (answer, roles) = tokio::join!(
            read_answer::<Answer>(dungeons::read(
                known.visit.engine(),
                known.visit.member.clone(),
                known.visit.request_to("/economy/dungeons")
            )),
            form_choices::roles(known.visit),
        );
        let answer = answer?;
        let roles = roles.unwrap_or_default();
        let has_room = answer.dungeons.len() < answer.limits.dungeons_max;
        let may_add = known.may_manage && has_room && !answer.bosses.is_empty();
        let edited = known
            .asked
            .edit
            .as_deref()
            .filter(|_| known.may_manage)
            .and_then(|id| answer.dungeons.iter().find(|dungeon| dungeon.id == id));
        let is_written = edited.is_some() || (may_add && known.asked.new.is_some());
        let dungeons = answer
            .dungeons
            .iter()
            .map(|dungeon| Card::of(dungeon, &roles, known))
            .collect();
        let form = if is_written {
            Some(Form::of(edited, &answer, roles, known).await)
        } else {
            None
        };
        Some(Self {
            dungeons,
            has_bosses: !answer.bosses.is_empty(),
            may_add,
            form,
        })
    }
}
