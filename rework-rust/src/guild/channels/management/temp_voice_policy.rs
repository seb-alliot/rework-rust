//! The rules of the temporary voice channels, as the server saved them and
//! as they apply: nothing else checks that JSON, so what is missing or wrong
//! in it reads as the usual value.
use std::collections::{HashMap, HashSet};

use runique::prelude::{Serialize, serde_json::Value};

use crate::discord_id;
use base_writing::sent_values::{cut_text, number};

/// The name a generator gives its channels when it has none of its own. It
/// is written on Discord then kept: it doesn't follow the server's language.
pub const USUAL_NAME: &str = "🔊 Salon de {user}";
const LONGEST_NAME: usize = 100;
/// Discord takes no more seats in a voice channel.
pub const MOST_SEATS: u32 = 99;
const MOST_ROLES_LET_IN: usize = 10;
const MOST_MORE_GENERATORS: usize = 25;

/// What the owner of a channel may do in it, in the order the page shows it.
const OWNER_POWERS: [&str; 5] = ["mute", "deafen", "move", "manageChannel", "manageMessages"];
/// What owners could do before the powers were a setting.
const FIRST_OWNER_POWERS: [&str; 3] = ["mute", "deafen", "move"];
const TEXT_CHATS: [&str; 5] = ["inherit", "open", "inVoice", "locked", "nobody"];
const VISIBILITIES: [&str; 3] = ["tous", "acces", "prive"];

/// What a generator may show differently from the server: the key the page
/// sends, the key of the saved JSON, and the values taken.
const SHOWN_ITS_OWN_WAY: [(&str, &str, &[&str]); 5] = [
    ("mode", "panelMode", &["CLASSIC", "FLAT"]),
    (
        "disposition",
        "stateLayout",
        &["GRID3", "GRID2", "TABLE", "CARDS"],
    ),
    ("teinte", "stateColors", &["NEUTRAL", "DARK", "LIGHT"]),
    ("composants", "panelComponents", &["V1", "V2"]),
    (
        "repliReservation",
        "reservationFallbackMode",
        &["MEMBERS", "ANY_ROLE", "FORBIDDEN"],
    ),
];

/// The one of `known` that `value` names.
fn known_value(known: &[&'static str], value: Option<&Value>) -> Option<&'static str> {
    let value = value?.as_str()?;
    known.iter().copied().find(|one| *one == value)
}

fn seats(value: Option<&Value>) -> i64 {
    let most = f64::from(MOST_SEATS);
    number(value).map_or(0, |seats| seats.trunc().clamp(0.0, most) as i64)
}

/// The roles let in without asking, each once. `@everyone`, whose identifier
/// is the server's, is left out: letting it in would empty the lock.
fn roles_let_in<'a>(value: Option<&'a Value>, everyone: &str) -> Vec<&'a str> {
    let mut roles: Vec<&str> = Vec::new();
    for role in value.and_then(Value::as_array).into_iter().flatten() {
        if let Some(role) = discord_id(Some(role))
            && role != everyone
            && !roles.contains(&role)
        {
            roles.push(role);
        }
    }
    roles.truncate(MOST_ROLES_LET_IN);
    roles
}

/// The owner's powers. A list, even empty, says what they are; nothing said
/// leaves the first ones.
fn owner_powers(value: Option<&Value>) -> Vec<&'static str> {
    let Some(chosen) = value.and_then(Value::as_array) else {
        return FIRST_OWNER_POWERS.to_vec();
    };
    let is_chosen = |power: &&str| chosen.iter().any(|one| one.as_str() == Some(*power));
    OWNER_POWERS.into_iter().filter(is_chosen).collect()
}

/// What a server and each of its generators set on their own.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules<'a> {
    pub user_limit: i64,
    pub lock_on_create: bool,
    pub auto_allow_role_ids: Vec<&'a str>,
    pub text_chat: &'static str,
    pub owner_powers: Vec<&'static str>,
}

impl<'a> Rules<'a> {
    fn of(saved: Option<&'a Value>, everyone: &str) -> Self {
        let field = |name: &str| saved.and_then(|saved| saved.get(name));
        Self {
            user_limit: seats(field("userLimit")),
            lock_on_create: field("lockOnCreate") == Some(&Value::Bool(true)),
            auto_allow_role_ids: roles_let_in(field("autoAllowRoleIds"), everyone),
            text_chat: known_value(&TEXT_CHATS, field("textChat")).unwrap_or("inherit"),
            owner_powers: owner_powers(field("ownerPowers")),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy<'a> {
    #[serde(flatten)]
    pub rules: Rules<'a>,
    pub visibilite: &'static str,
    pub reglages_perso: bool,
}

/// The whole policy `saved` describes, every field with a value.
pub fn policy<'a>(saved: Option<&'a Value>, everyone: &str) -> Policy<'a> {
    let field = |name: &str| saved.and_then(|saved| saved.get(name));
    Policy {
        rules: Rules::of(saved, everyone),
        visibilite: known_value(&VISIBILITIES, field("visibilite")).unwrap_or("tous"),
        reglages_perso: field("reglagesPerso")
            .and_then(Value::as_bool)
            .unwrap_or(true),
    }
}

/// What the generator `saved` shows its own way, by the key of the saved JSON. A key
/// that is missing follows the server: an unknown value is left out instead of being
/// replaced.
pub fn looks_of(saved: &Value) -> HashMap<&'static str, &'static str> {
    let looks = SHOWN_ITS_OWN_WAY.into_iter();
    let looks = looks.filter_map(|(sent_as, saved_as, taken_values)| {
        let value = saved.get(sent_as).filter(|value| !value.is_null());
        let value = value.or_else(|| saved.get(saved_as));
        Some((saved_as, known_value(taken_values, value)?))
    });
    looks.collect()
}

/// A generator added to the main one. Who sees the channels and whether members keep
/// their own settings are the server's alone.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Generator<'a> {
    channel_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    category_id: Option<&'a str>,
    name_template: &'a str,
    required_role_id: Option<&'a str>,
    #[serde(flatten)]
    rules: Rules<'a>,
    /// Those of `SHOWN_ITS_OWN_WAY` it has.
    #[serde(flatten)]
    looks: HashMap<&'static str, &'static str>,
}

/// The generators added to the main one, as a save would keep them. Two on
/// one channel, or one on the main generator's, would never be reached.
pub(crate) fn more_generators<'a>(
    saved: Option<&'a Value>,
    everyone: &str,
    main_channel: Option<&str>,
) -> Vec<Generator<'a>> {
    let mut generators = Vec::new();
    let mut taken: HashSet<&str> = main_channel
        .filter(|id| !id.is_empty())
        .into_iter()
        .collect();
    for entry in saved.and_then(Value::as_array).into_iter().flatten() {
        if !entry.is_object() {
            continue;
        }
        let Some(channel_id) = discord_id(entry.get("channelId")) else {
            continue;
        };
        if !taken.insert(channel_id) {
            continue;
        }
        let own_name = entry.get("nameTemplate").and_then(Value::as_str);
        let own_name = own_name.map(str::trim).filter(|name| !name.is_empty());
        generators.push(Generator {
            channel_id,
            category_id: discord_id(entry.get("categoryId")),
            name_template: own_name.map_or(USUAL_NAME, |name| cut_text(name, LONGEST_NAME)),
            required_role_id: discord_id(entry.get("requiredRoleId")),
            rules: Rules::of(Some(entry), everyone),
            looks: looks_of(entry),
        });
        if generators.len() >= MOST_MORE_GENERATORS {
            break;
        }
    }
    generators
}
