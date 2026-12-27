//! The settings as the bot keeps them, in the fields of the page.
use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{
    choices::{Field, Fields, Lists, Picks, is_gone, objects, picked_choices, string, strings},
    fields::{NAMED, NUMBERS, SWITCHES, TEXTS},
    ticket_kinds::Profile,
};

/// The texts, switches and numbers saved, or what they are at first.
pub(super) fn saved_values(config: &Map<String, Value>) -> Fields<'_> {
    let texts = TEXTS.map(|name| (name, string(config, name).into()));
    let named = NAMED.map(|(name, usual)| {
        let saved = string(config, name);
        let shown = if saved.is_empty() { usual } else { saved };
        (name, shown.into())
    });
    let is_dropdown = string(config, "ticketEmbedType") == "DROPDOWN";
    let embed_type = if is_dropdown { "DROPDOWN" } else { "BUTTONS" };
    let switches = SWITCHES.map(|(name, usual)| {
        let on = config.get(name).and_then(Value::as_bool).unwrap_or(usual);
        (name, Field::Switch(on))
    });
    let numbers = NUMBERS.map(|(name, usual)| {
        let saved = config.get(name).and_then(Value::as_f64);
        let shown = saved
            .map(|number| number.to_string())
            .or(usual.map(|number| number.to_string()))
            .unwrap_or_default();
        (name, Field::Text(shown.into()))
    });
    texts
        .into_iter()
        .chain(named)
        .chain([("ticketEmbedType", embed_type.into())])
        .chain(switches)
        .chain(numbers)
        .collect()
}

/// The choices picked in each list, and the fields whose choice is gone.
pub(super) fn named_picks<'a>(
    config: &'a Map<String, Value>,
    lists: Lists<'a>,
    values: &mut Fields<'a>,
) -> (Picks<'a>, Vec<&'static str>) {
    let mut picks = HashMap::new();
    let mut missing = Vec::new();
    for (name, list) in [
        ("ticketCategoryId", lists.categories),
        ("ticketChannelId", lists.channels),
        ("ticketLogChannelId", lists.channels),
        ("ticketDmRelayChannelId", lists.channels),
        ("ticketStaffRoleId", lists.roles),
        ("ticketApprovalChannelId", lists.channels),
        ("ticketSatisfactionLogChannelId", lists.channels),
        ("ticketArchiveCategoryId", lists.categories),
    ] {
        let saved = string(config, name);
        if is_gone(saved, list) {
            missing.push(name);
        }
        picks.insert(name, picked_choices(&[saved], list));
    }
    for name in [
        "ticketStaffRoleIds",
        "ticketSupervisorRoleIds",
        "ticketPingRoleIds",
        "ticketQuotaStaffLoadBypassRoleIds",
    ] {
        let ids = strings(config, name);
        picks.insert(name, picked_choices(&ids, lists.roles));
        values.insert(name, Field::Ids(ids));
    }
    (picks, missing)
}

pub(super) fn profiles_of(config: &Map<String, Value>) -> Vec<Profile<'_>> {
    objects(config, "ticketReplyProfiles")
        .enumerate()
        .map(|(at, profile)| Profile {
            at,
            id: string(profile, "id").into(),
            name: string(profile, "name"),
            avatar_url: string(profile, "avatarUrl"),
        })
        .collect()
}
