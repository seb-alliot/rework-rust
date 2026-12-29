//! The points the clans earned, one movement at a time.

use super::{
    answers::{Face, Score},
    people::{Clans, People},
};
use base_writing::format::iso_date;
use entities_community_life::clan_contribution_event as event;
use guild_progression::clans::WHOLE_CLAN;

pub fn shown(event: event::Model, clans: &Clans, people: &People) -> Score {
    let is_clan = event.user_id == WHOLE_CLAN;
    let clan_name = clans.name_of(&event.clan_id);
    let face = if is_clan {
        Face {
            display_name: clan_name.clone().unwrap_or_else(|| "Clan".to_string()),
            avatar_url: None,
        }
    } else {
        people.face(&event.user_id)
    };
    Score {
        amount: event.amount,
        credit: event.credit.unwrap_or(0),
        is_clan,
        face,
        clan_name,
        clan_color: clans.color_of(&event.clan_id),
        created_at: iso_date(&event.created_at),
        source: event.source,
        user_id: (!is_clan).then_some(event.user_id),
        id: event.id,
    }
}
