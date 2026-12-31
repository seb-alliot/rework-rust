//! `PATCH /announcement`: the messages of arrival, departure and boost, and the roles
//! given alone. What isn't sent stays as it is.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use super::{card_design, check_chosen, enter, link_buttons, messages};
use base_database::{
    db::read_column,
    whole_row::{changed_row, whole_row},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{is_hex_color, strings_in},
    sent_values::{cut_text, is_truthy, text},
};
use entities_protection::raid_protection_config as raid;
use entities_servers::welcome_config as settings;
use guild_core::{
    access::{Doing, InGuild, Own},
    journal,
};

const LAYOUTS: [&str; 3] = ["TEXT", "EMBED", "V2"];
const BACKGROUNDS: [&str; 4] = ["KOTBO", "LIGHT", "DARK", "CUSTOM"];
const SCOPES: [&str; 3] = ["STATUS", "ACTIVITY", "BOTH"];

/// The texts drawn from beside the first one.
const MOST_EXTRA_TEXTS: usize = 9;
const LONGEST_TEXT: usize = 2000;
const LONGEST_KEYWORD: usize = 100;

const CHANNELS: [&str; 3] = ["welcomeChannelId", "leaveChannelId", "boostChannelId"];
const ROLES: [&str; 3] = ["joinRoleId", "tagAutoRoleId", "statusScanRoleId"];
/// The cards drawn in the editor.
const DESIGNS: [&str; 3] = ["welcomeCardDesign", "leaveCardDesign", "boostCardDesign"];
const KEPT_AS_SENT: [&str; 16] = [
    "welcomeEnabled",
    "welcomeMessage",
    "welcomeImageEnabled",
    "welcomeImageUrl",
    "welcomePingMember",
    "welcomeDeleteOnLeave",
    "leaveEnabled",
    "leaveMessage",
    "leaveImageEnabled",
    "leaveImageUrl",
    "boostEnabled",
    "boostMessage",
    "boostImageEnabled",
    "boostImageUrl",
    "tagAutoRoleEnabled",
    "statusScanEnabled",
];

/// `PATCH /announcement`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    if !is_truthy(&body) {
        return Err(Failure::wrong("api.body_missing"));
    }
    let sent = match body {
        Value::Object(sent) => sent,
        _ => Map::new(),
    };
    let saved = save(&engine, &member, sent).await?;
    Ok(messages::answer(&saved))
}

/// Writes the settings `sent`, by the names of the bot.
pub async fn save(
    engine: &AEngine,
    member: &InGuild,
    mut sent: Map<String, Value>,
) -> Result<settings::Model, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter(db, member, Doing::Writing).await?;

    if let Some(role) = sent.get("joinRoleId").filter(|role| is_truthy(role)) {
        // Everyone has the first one, and the captcha takes the second one back.
        let unverified: Option<Option<String>> = read_column::<raid::Entity, _>(
            db,
            raid::Column::CaptchaUnverifiedRoleId,
            (raid::Column::GuildId, guild_id),
        )
        .await?;
        if *role == guild_id || unverified.flatten().is_some_and(|id| *role == *id) {
            return Err(Failure::wrong("api.arrival_role_refused"));
        }
    }
    // `null` gives the usual card back; any other drawing is right as a whole.
    for name in DESIGNS {
        if let Some(design) = sent.get_mut(name).filter(|design| !design.is_null()) {
            *design = card_design::checked(design)
                .ok_or_else(|| Failure::wrong("api.welcome_card_invalid"))?;
        }
    }
    correct(&mut sent);

    let current = messages::settings_of(db, guild_id).await?;
    check_chosen(guild_id, &whole_row(&current), &sent, &CHANNELS, &ROLES).await?;
    let saved = if sent.is_empty() {
        current
    } else {
        let row =
            changed_row(&current, &sent).map_err(|_| Failure::wrong("api.payload_invalid"))?;
        row.update(db).await?
    };

    // The bot keeps the roles it gives alone in memory.
    forget_server_at_once(engine, guild_id).await;
    let details = format!(
        "Modifications appliquées. Accueil: {}, Départ: {}, Boost: {}, Tag Auto-Role: {}",
        saved.welcome_enabled,
        saved.leave_enabled,
        saved.boost_enabled,
        saved.tag_auto_role_enabled,
    );
    let action = "Mise à jour Annonces/Auto-Rôle";
    journal::note_by_hand(db, member, "Announcement", action, &details).await;
    Ok(saved)
}

/// Keeps of what is `sent` what the bot understands.
fn correct(sent: &mut Map<String, Value>) {
    let corrected = ["welcomeCardColor", "welcomeExtraMessages", "welcomeButtons"];
    let chosen = [
        ("welcomeLayout", LAYOUTS.as_slice()),
        ("welcomeCardBackground", BACKGROUNDS.as_slice()),
        ("statusScanScope", SCOPES.as_slice()),
    ];
    sent.retain(|name, value| {
        let name = name.as_str();
        if let Some((_, choices)) = chosen.iter().find(|(field, _)| *field == name) {
            return value.as_str().is_some_and(|value| choices.contains(&value));
        }
        match name {
            "welcomePingMember" | "welcomeDeleteOnLeave" => value.is_boolean(),
            "welcomeExtraMessages" => value.is_array(),
            "statusScanKeyword" => !value.is_null(),
            _ => {
                corrected.contains(&name)
                    || CHANNELS.contains(&name)
                    || ROLES.contains(&name)
                    || DESIGNS.contains(&name)
                    || KEPT_AS_SENT.contains(&name)
            }
        }
    });
    if let Some(color) = sent.get_mut("welcomeCardColor") {
        let written = text(Some(color)).to_ascii_lowercase();
        *color = json!(is_hex_color(&written).then_some(written));
    }
    if let Some(texts) = sent.get_mut("welcomeExtraMessages") {
        let kept: Vec<&str> = strings_in(texts)
            .filter(|text| !text.trim().is_empty())
            .map(|text| cut_text(text, LONGEST_TEXT))
            .take(MOST_EXTRA_TEXTS)
            .collect();
        *texts = json!(kept);
    }
    if let Some(buttons) = sent.get_mut("welcomeButtons") {
        *buttons = json!(link_buttons::read(buttons));
    }
    if let Some(Value::String(keyword)) = sent.get_mut("statusScanKeyword") {
        *keyword = cut_text(keyword, LONGEST_KEYWORD).to_string();
    }
}
