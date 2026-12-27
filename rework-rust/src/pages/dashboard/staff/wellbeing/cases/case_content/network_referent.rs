//! The referent of the network a case is given to.
use runique::prelude::*;

use super::Held;
use crate::saved::CaseItem;
use tools::writing::translated_texts::text_with;

#[derive(Serialize)]
pub(super) struct Referent<'a> {
    is_set: bool,
    /// `None` while their cell no longer shares with the network.
    current: Option<NetworkName<'a>>,
    candidates: Vec<NetworkChoice<'a>>,
}

#[derive(Serialize)]
struct NetworkName<'a> {
    name: &'a str,
    guild: &'a str,
}

#[derive(Serialize)]
struct NetworkChoice<'a> {
    user_id: &'a str,
    guild_id: &'a str,
    label: String,
}

pub(super) fn referent<'a>(case: &CaseItem, held: &Held<'a>) -> Option<Referent<'a>> {
    let set = case.network_referent_id.as_deref();
    let candidates = held.pool.map_or(&[][..], |pool| &pool.candidates[..]);
    if set.is_none() && !held.pool.is_some_and(|pool| pool.available) {
        return None;
    }
    Some(Referent {
        is_set: set.is_some(),
        current: candidates
            .iter()
            .find(|entry| {
                Some(entry.user_id.as_str()) == set
                    && Some(entry.guild_id.as_str()) == case.network_referent_guild_id.as_deref()
            })
            .map(|entry| NetworkName {
                name: &entry.name,
                guild: &entry.guild_name,
            }),
        candidates: candidates
            .iter()
            .map(|entry| NetworkChoice {
                user_id: &entry.user_id,
                guild_id: &entry.guild_id,
                label: text_with(
                    "wb_network_referent_option",
                    &[
                        ("name", &entry.name),
                        ("guild", &entry.guild_name),
                        ("count", &entry.active.to_string()),
                    ],
                ),
            })
            .collect(),
    })
}
