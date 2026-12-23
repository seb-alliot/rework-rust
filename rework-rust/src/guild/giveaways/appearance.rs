//! How the draws of a server look and what they say, as the bot's
//! `giveawayAppearance.ts` and `giveawayConfigService.ts` read it: the usual
//! texts of each language, and what is kept of a free object.
use runique::prelude::serde_json::{Map, Value, json};

use crate::common::{
    format::is_discord_id,
    sent_values::{clamped, length, number},
};

const COLORS: [&str; 4] = [
    "embedColorActive",
    "embedColorPending",
    "embedColorEnded",
    "embedColorValidated",
];
const IMAGES: [&str; 2] = ["thumbnailUrl", "imageUrl"];
/// Each text and its longest length. An empty one is refused: the setting in
/// place is kept instead.
const TEXTS: [(&str, usize); 14] = [
    ("titleTemplate", 200),
    ("descriptionTemplate", 3000),
    ("footerTemplate", 200),
    ("joinButtonLabel", 80),
    ("announceWinnersTemplate", 1500),
    ("announceNoWinnerTemplate", 1500),
    ("joinReplyTemplate", 1500),
    ("leaveReplyTemplate", 1500),
    ("deniedBlockedTemplate", 1500),
    ("deniedRequiredTemplate", 1500),
    ("deniedAccountAgeTemplate", 1500),
    ("deniedMemberAgeTemplate", 1500),
    ("deniedLevelTemplate", 1500),
    ("deniedLinkedTemplate", 1500),
];
/// A button without an emoji is a choice: this one may be emptied.
const EMOJI: &str = "joinButtonEmoji";
const LONGEST_EMOJI: usize = 64;
const BUTTON_STYLE: &str = "joinButtonStyle";
const BUTTON_STYLES: [&str; 4] = ["PRIMARY", "SECONDARY", "SUCCESS", "DANGER"];
const LONGEST_ADDRESS: usize = 500;
/// Beyond this weight a draw is no longer one.
const HIGHEST_WEIGHT: f64 = 10.0;
const MOST_DAYS: i32 = 3650;
const HIGHEST_LEVEL: i32 = 1000;

pub(super) fn language(french: bool) -> &'static str {
    if french { "fr" } else { "en" }
}

/// The colours and texts of a server that set nothing.
pub(super) fn usual(french: bool) -> Map<String, Value> {
    let usual = if french {
        json!({
            "embedColorActive": "#5865F2",
            "embedColorPending": "#FAA81A",
            "embedColorEnded": "#ED4245",
            "embedColorValidated": "#57F287",
            "titleTemplate": "GIVEAWAY : {prize}",
            "descriptionTemplate": "{description}Cliquez sur le bouton ci-dessous pour participer !\n{bonus}{bonusRoles}\n**Fin :** {endsRelative} ({endsAt})\n**Nombre de gagnants :** {winnerCount}\n**Participants :** {participants}",
            "footerTemplate": "ID : {id}",
            "thumbnailUrl": null,
            "imageUrl": null,
            "joinButtonLabel": "Rejoindre",
            "joinButtonEmoji": "",
            "joinButtonStyle": "PRIMARY",
            "announceWinnersTemplate": "Félicitations à {winners} qui gagne(nt) **{prize}** !",
            "announceNoWinnerTemplate": "Personne n'a participé au giveaway pour **{prize}**, il n'y a donc pas de gagnant.",
            "joinReplyTemplate": "Inscription validée ! Bonne chance !",
            "leaveReplyTemplate": "Vous vous êtes retiré du giveaway.",
            "deniedBlockedTemplate": "L'un de tes rôles t'exclut des giveaways de ce serveur.",
            "deniedRequiredTemplate": "Tu n'as pas le rôle requis pour participer aux giveaways de ce serveur.",
            "deniedAccountAgeTemplate": "Ton compte Discord doit avoir au moins {minAccountAgeDays} jour(s) pour participer.",
            "deniedMemberAgeTemplate": "Tu dois être sur le serveur depuis au moins {minMemberAgeDays} jour(s) pour participer.",
            "deniedLevelTemplate": "Tu dois être niveau {minLevel} au minimum pour participer.",
            "deniedLinkedTemplate": "Un autre de tes comptes participe déjà à ce concours.",
        })
    } else {
        json!({
            "embedColorActive": "#5865F2",
            "embedColorPending": "#FAA81A",
            "embedColorEnded": "#ED4245",
            "embedColorValidated": "#57F287",
            "titleTemplate": "GIVEAWAY: {prize}",
            "descriptionTemplate": "{description}Click the button below to enter!\n{bonus}{bonusRoles}\n**Ends:** {endsRelative} ({endsAt})\n**Winners:** {winnerCount}\n**Entrants:** {participants}",
            "footerTemplate": "ID: {id}",
            "thumbnailUrl": null,
            "imageUrl": null,
            "joinButtonLabel": "Enter",
            "joinButtonEmoji": "",
            "joinButtonStyle": "PRIMARY",
            "announceWinnersTemplate": "Congratulations {winners}, you won **{prize}**!",
            "announceNoWinnerTemplate": "Nobody entered the giveaway for **{prize}**, so there is no winner.",
            "joinReplyTemplate": "You are in! Good luck!",
            "leaveReplyTemplate": "You have withdrawn from the giveaway.",
            "deniedBlockedTemplate": "One of your roles keeps you out of this server's giveaways.",
            "deniedRequiredTemplate": "You do not have the role required to enter this server's giveaways.",
            "deniedAccountAgeTemplate": "Your Discord account must be at least {minAccountAgeDays} day(s) old to enter.",
            "deniedMemberAgeTemplate": "You must have been on the server for at least {minMemberAgeDays} day(s) to enter.",
            "deniedLevelTemplate": "You must be level {minLevel} or above to enter.",
            "deniedLinkedTemplate": "Another of your accounts has already entered this giveaway.",
        })
    };
    match usual {
        Value::Object(usual) => usual,
        _ => Map::new(),
    }
}

/// What the bot writes by itself in an announcement, which the preview of the
/// dashboard shows in the server's language.
pub(super) fn written_by_bot(french: bool) -> Value {
    if french {
        json!({
            "rewardsTitle": "En plus du lot :",
            "coins": "Pièces :",
            "xp": "XP RPG :",
            "item": "Objet :",
            "validation": "Validation du staff requise",
            "bonusRolesTitle": "Chances supplémentaires :",
        })
    } else {
        json!({
            "rewardsTitle": "On top of the prize:",
            "coins": "Coins:",
            "xp": "RPG XP:",
            "item": "Item:",
            "validation": "Staff validation required",
            "bonusRolesTitle": "Extra chances:",
        })
    }
}

fn is_hex_color(text: &str) -> bool {
    text.len() == 7
        && text.starts_with('#')
        && text
            .bytes()
            .skip(1)
            .all(|letter| letter.is_ascii_hexdigit())
}

/// Discord refuses an image that isn't served over HTTPS.
fn is_https(address: &str) -> bool {
    reqwest::Url::parse(address).is_ok_and(|address| address.scheme() == "https")
}

/// What is usable of the appearance in a free object: a value that can't be
/// used is left out, so that what it would replace stays.
pub(super) fn kept(source: &Value) -> Map<String, Value> {
    let mut kept = Map::new();
    let Some(source) = source.as_object() else {
        return kept;
    };

    for key in COLORS {
        let color = source.get(key).and_then(Value::as_str).map(str::trim);
        if let Some(color) = color.filter(|color| is_hex_color(color)) {
            kept.insert(key.to_string(), json!(color.to_uppercase()));
        }
    }
    for key in IMAGES {
        match source.get(key) {
            Some(Value::Null) => {
                kept.insert(key.to_string(), Value::Null);
            }
            Some(Value::String(address)) => {
                let address = address.trim();
                if address.is_empty() {
                    kept.insert(key.to_string(), Value::Null);
                } else if length(address) <= LONGEST_ADDRESS && is_https(address) {
                    kept.insert(key.to_string(), json!(address));
                }
            }
            _ => {}
        }
    }
    for (key, longest) in TEXTS {
        let text = source.get(key).and_then(Value::as_str).map(str::trim);
        if let Some(text) = text.filter(|text| !text.is_empty() && length(text) <= longest) {
            kept.insert(key.to_string(), json!(text));
        }
    }
    let emoji = source.get(EMOJI).and_then(Value::as_str).map(str::trim);
    if let Some(emoji) = emoji.filter(|emoji| length(emoji) <= LONGEST_EMOJI) {
        kept.insert(EMOJI.to_string(), json!(emoji));
    }
    if let Some(style) = source.get(BUTTON_STYLE).and_then(Value::as_str) {
        let style = style.to_uppercase();
        if BUTTON_STYLES.contains(&style.as_str()) {
            kept.insert(BUTTON_STYLE.to_string(), json!(style));
        }
    }
    kept
}

/// The usual appearance with `layer` over it.
pub(super) fn with(french: bool, layer: &Map<String, Value>) -> Map<String, Value> {
    let mut appearance = usual(french);
    for (key, value) in &mut appearance {
        if let Some(chosen) = layer.get(key) {
            *value = chosen.clone();
        }
    }
    appearance
}

/// Plausible Discord identifiers, each once.
fn role_ids(sent: &Value) -> Vec<&str> {
    let mut ids: Vec<&str> = Vec::new();
    for id in sent.as_array().into_iter().flatten() {
        let plausible = id.as_str().filter(|id| is_discord_id(id));
        if let Some(id) = plausible.filter(|id| !ids.contains(id)) {
            ids.push(id);
        }
    }
    ids
}

/// The extra chances of each role: a role counts once, with its last weight,
/// and a weight of 1 is no advantage.
pub(super) fn extra_chances(sent: &Value) -> Vec<Value> {
    let mut by_role: Vec<(&str, i64)> = Vec::new();
    for entry in sent.as_array().into_iter().flatten() {
        let role = entry.get("roleId").and_then(Value::as_str);
        let Some(role) = role.filter(|role| is_discord_id(role)) else {
            continue;
        };
        let Some(weight) = number(entry.get("weight")) else {
            continue;
        };
        let weight = weight.trunc().clamp(1.0, HIGHEST_WEIGHT) as i64;
        if weight <= 1 {
            continue;
        }
        match by_role.iter_mut().find(|(known, _)| *known == role) {
            Some(known) => known.1 = weight,
            None => by_role.push((role, weight)),
        }
    }
    by_role
        .into_iter()
        .map(|(role, weight)| json!({ "roleId": role, "weight": weight }))
        .collect()
}

/// The identifier of a channel, `null` when it isn't plausible.
pub(super) fn channel_id(sent: &Value) -> Value {
    match sent.as_str().filter(|id| is_discord_id(id)) {
        Some(id) => json!(id),
        None => Value::Null,
    }
}

/// What is usable of the settings of the draws in a free object: a key that
/// wasn't sent stays out, so that nothing it didn't carry is overwritten.
pub(super) fn kept_settings(source: &Value) -> Map<String, Value> {
    let mut settings = kept(source);
    let Some(source) = source.as_object() else {
        return settings;
    };

    for key in ["managerRoleIds", "requiredRoleIds", "blockedRoleIds"] {
        if let Some(sent) = source.get(key) {
            settings.insert(key.to_string(), json!(role_ids(sent)));
        }
    }
    let thresholds = [
        ("minAccountAgeDays", MOST_DAYS),
        ("minMemberAgeDays", MOST_DAYS),
        ("minLevel", HIGHEST_LEVEL),
    ];
    for (key, highest) in thresholds {
        if source.contains_key(key) {
            settings.insert(
                key.to_string(),
                json!(clamped(source.get(key), 0..=highest, 0)),
            );
        }
    }
    for key in ["blockLinkedAccounts", "clanBonusEnabled", "showBonusRoles"] {
        if let Some(sent) = source.get(key) {
            settings.insert(key.to_string(), json!(sent.as_bool() == Some(true)));
        }
    }
    if let Some(sent) = source.get("bonusEntries") {
        settings.insert("bonusEntries".to_string(), json!(extra_chances(sent)));
    }
    if source.contains_key("clanBonusWeight") {
        // A weight of 1 gives nothing: 2 at least, so that the box and the draw agree.
        let weight = Ord::max(clamped(source.get("clanBonusWeight"), 0..=10, 0), 2);
        settings.insert("clanBonusWeight".to_string(), json!(weight));
    }
    if let Some(sent) = source.get("defaultChannelId") {
        settings.insert("defaultChannelId".to_string(), channel_id(sent));
    }
    settings
}
