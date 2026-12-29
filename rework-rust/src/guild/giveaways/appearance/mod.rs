//! How the draws of a server look and what they say, as the bot's
//! `giveawayAppearance.ts` and `giveawayConfigService.ts` read it: the usual
//! texts of each language, and what is kept of a free object.
mod chances_and_channel;

use runique::prelude::{
    LazyLock, Serialize,
    serde_json::{Map, Value, json},
};

use base_writing::sent_values::length;

use base_writing::format::is_hex_color;
pub use chances_and_channel::ListedExtraChance;
pub(super) use chances_and_channel::{channel_id, extra_chances, kept_settings};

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

pub(super) fn language(french: bool) -> &'static str {
    if french { "fr" } else { "en" }
}

/// The colours and texts of a server that set nothing.
pub(super) fn usual_appearance(french: bool) -> &'static Map<String, Value> {
    static FRENCH: LazyLock<Map<String, Value>> = LazyLock::new(|| usual_texts(true));
    static ENGLISH: LazyLock<Map<String, Value>> = LazyLock::new(|| usual_texts(false));
    if french { &FRENCH } else { &ENGLISH }
}

fn usual_texts(french: bool) -> Map<String, Value> {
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
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WrittenByBot {
    pub(crate) rewards_title: &'static str,
    pub(crate) coins: &'static str,
    pub(crate) xp: &'static str,
    pub(crate) item: &'static str,
    pub(crate) validation: &'static str,
    pub(crate) bonus_roles_title: &'static str,
}

pub(super) fn written_by_bot(french: bool) -> &'static WrittenByBot {
    if french {
        &WrittenByBot {
            rewards_title: "En plus du lot :",
            coins: "Pièces :",
            xp: "XP RPG :",
            item: "Objet :",
            validation: "Validation du staff requise",
            bonus_roles_title: "Chances supplémentaires :",
        }
    } else {
        &WrittenByBot {
            rewards_title: "On top of the prize:",
            coins: "Coins:",
            xp: "RPG XP:",
            item: "Item:",
            validation: "Staff validation required",
            bonus_roles_title: "Extra chances:",
        }
    }
}

/// Discord refuses an image that isn't served over HTTPS.
fn is_https(address: &str) -> bool {
    reqwest::Url::parse(address).is_ok_and(|address| address.scheme() == "https")
}

/// What is usable of the appearance in a free object: a value that can't be
/// used is left out, so that what it would replace stays.
pub(super) fn usable_appearance(source: &Value) -> Map<String, Value> {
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
pub(super) fn usual_appearance_with(
    french: bool,
    mut layer: Map<String, Value>,
) -> Map<String, Value> {
    for (key, usual) in usual_appearance(french) {
        if !layer.contains_key(key) {
            layer.insert(key.clone(), usual.clone());
        }
    }
    layer
}
