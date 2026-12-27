//! The settings as the bot keeps them, in the fields of the page.
use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{
    choices::{Lists, is_gone, picked_choices, string, strings},
    fields::{NAMED, NUMBERS, SWITCHES, TEXTS},
    ticket_kinds::Profile,
};
use tools::forms::form_choices::Choice;

/// The texts, switches and numbers saved, or what they are at first.
pub(super) fn saved_values(config: &Map<String, Value>) -> Map<String, Value> {
    let mut values = Map::new();
    for name in TEXTS {
        values.insert(name.into(), Value::from(string(config, name)));
    }
    for (name, usual) in NAMED {
        let saved = string(config, name);
        values.insert(
            name.into(),
            Value::from(if saved.is_empty() {
                usual.to_string()
            } else {
                saved
            }),
        );
    }
    let embed_type = if string(config, "ticketEmbedType") == "DROPDOWN" {
        "DROPDOWN"
    } else {
        "BUTTONS"
    };
    values.insert("ticketEmbedType".into(), Value::from(embed_type));
    for (name, usual) in SWITCHES {
        let on = config.get(name).and_then(Value::as_bool).unwrap_or(usual);
        values.insert(name.into(), Value::from(on));
    }
    for (name, usual) in NUMBERS {
        let saved = config.get(name).and_then(Value::as_f64);
        let shown = saved
            .map(|number| number.to_string())
            .or(usual.map(|number| number.to_string()))
            .unwrap_or_default();
        values.insert(name.into(), Value::from(shown));
    }
    values
}

/// The choices picked in each list, and the fields whose choice is gone.
pub(super) fn named_picks(
    config: &Map<String, Value>,
    lists: &Lists<'_>,
    values: &mut Map<String, Value>,
) -> (HashMap<&'static str, Vec<Choice>>, Vec<&'static str>) {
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
        if is_gone(&saved, list) {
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
        values.insert(name.into(), Value::from(ids));
    }
    (picks, missing)
}

pub(super) fn profiles_of(config: &Map<String, Value>) -> Vec<Profile> {
    config
        .get("ticketReplyProfiles")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_object)
        .enumerate()
        .map(|(at, profile)| Profile {
            at,
            id: string(profile, "id"),
            name: string(profile, "name"),
            avatar_url: string(profile, "avatarUrl"),
        })
        .collect()
}
