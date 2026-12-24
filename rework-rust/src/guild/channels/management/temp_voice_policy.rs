//! The rules of the temporary voice channels, as the server saved them and
//! as they apply: nothing else checks that JSON, so what is missing or wrong
//! in it reads as the usual value.
use runique::serde_json::{Map, Value, json};

use base::common::web::sent_values::{cut_text, number};

/// The name a generator gives its channels when it has none of its own. It
/// is written on Discord then kept: it doesn't follow the server's language.
const USUAL_NAME: &str = "🔊 Salon de {user}";
const LONGEST_NAME: usize = 100;
/// Discord takes no more seats in a voice channel.
const MOST_SEATS: f64 = 99.0;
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

/// A Discord identifier, 17 to 20 digits; `None` for anything else.
fn discord_id(value: Option<&Value>) -> Option<&str> {
    let id = value?.as_str()?;
    let has_the_form =
        (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    has_the_form.then_some(id)
}

/// The one of `known` that `value` names.
fn known_value(known: &[&'static str], value: Option<&Value>) -> Option<&'static str> {
    let value = value?.as_str()?;
    known.iter().copied().find(|one| *one == value)
}

fn seats(value: Option<&Value>) -> i64 {
    number(value).map_or(0, |seats| seats.trunc().clamp(0.0, MOST_SEATS) as i64)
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

/// The whole policy `saved` describes, every field with a value.
pub(crate) fn policy(saved: Option<&Value>, everyone: &str) -> Value {
    let field = |name: &str| saved.and_then(|saved| saved.get(name));
    json!({
        "userLimit": seats(field("userLimit")),
        "lockOnCreate": field("lockOnCreate") == Some(&Value::Bool(true)),
        "autoAllowRoleIds": roles_let_in(field("autoAllowRoleIds"), everyone),
        "textChat": known_value(&TEXT_CHATS, field("textChat")).unwrap_or("inherit"),
        "ownerPowers": owner_powers(field("ownerPowers")),
        "visibilite": known_value(&VISIBILITIES, field("visibilite")).unwrap_or("tous"),
        "reglagesPerso": field("reglagesPerso").and_then(Value::as_bool).unwrap_or(true),
    })
}

/// The generators added to the main one, as a save would keep them. Two on
/// one channel, or one on the main generator's, would never be reached.
pub(crate) fn more_generators(
    saved: Option<&Value>,
    everyone: &str,
    main_channel: Option<&str>,
) -> Vec<Value> {
    let mut generators: Vec<Value> = Vec::new();
    let mut taken: Vec<&str> = main_channel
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
        if taken.contains(&channel_id) {
            continue;
        }
        taken.push(channel_id);

        let own_name = entry.get("nameTemplate").and_then(Value::as_str);
        let own_name = own_name.map(str::trim).filter(|name| !name.is_empty());
        let name = own_name.map_or(USUAL_NAME, |name| cut_text(name, LONGEST_NAME));
        let rules = policy(Some(entry), everyone);

        let mut generator = Map::new();
        generator.insert("channelId".into(), channel_id.into());
        if let Some(category) = discord_id(entry.get("categoryId")) {
            generator.insert("categoryId".into(), category.into());
        }
        generator.insert("nameTemplate".into(), name.into());
        generator.insert(
            "requiredRoleId".into(),
            discord_id(entry.get("requiredRoleId")).into(),
        );
        // Who sees the channels and whether members keep their own settings
        // are the server's alone.
        for kept in [
            "userLimit",
            "lockOnCreate",
            "autoAllowRoleIds",
            "textChat",
            "ownerPowers",
        ] {
            generator.insert(kept.into(), rules[kept].clone());
        }
        // A key that is missing follows the server: an unknown value is left
        // out instead of being replaced.
        for (sent_as, saved_as, taken_values) in SHOWN_ITS_OWN_WAY {
            let value = entry.get(sent_as).filter(|value| !value.is_null());
            let value = value.or_else(|| entry.get(saved_as));
            if let Some(value) = known_value(taken_values, value) {
                generator.insert(saved_as.into(), value.into());
            }
        }
        generators.push(Value::Object(generator));
        if generators.len() >= MOST_MORE_GENERATORS {
            break;
        }
    }
    generators
}
