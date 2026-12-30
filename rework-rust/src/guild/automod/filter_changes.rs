//! `PATCH /api/dashboard/guilds/{guild_id}/automod`: the filters sent, the others
//! staying as they are. The bot, which keeps them in memory, then writes them in
//! Discord's own AutoMod.
use std::ops::RangeInclusive;

use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

use super::{AUTOMOD, filters::of_server};
use base_bot::told::after_write::{NATIVE_AUTOMOD, tell_bot};
use base_database::whole_row::{changed_row, whole_row};
use base_discord::{
    DiscordError,
    rights::{permissions::MANAGE_GUILD, reach::BotReach},
    server_content::{automod_rules, choices::are_of_server, server},
};
use base_redis::{native_rules, shared_with_bot::forget_server_at_once};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::strings_in,
    sent_values::{clamped, is_truthy},
};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
};

/// The symbols of `@kotbo/shared` (`HATE_SYMBOLS`): id, sign, whether it is also
/// religious.
pub const HATE_SYMBOLS: [(&str, &str, bool); 5] = [
    ("swastika", "卐", true),
    ("manji", "卍", true),
    ("svasti_tibetan", "࿕", true),
    ("ss_runes", "ᛋᛋ", false),
    ("ss_lightning", "ϟϟ", false),
];
const HATE_ACTIONS: [&str; 3] = ["DELETE_ONLY", "DELETE_AND_WARN", "TIMEOUT"];

/// Not settings: the server, and a switch that is always on.
const KEPT: [&str; 2] = ["guildId", "discordAutoModEnabled"];

/// Which bots come in: the owner's to decide.
const BOTS: [&str; 3] = ["antiBotEnabled", "antiBotAction", "antiBotBypassUsers"];
/// Who gets the administrator permission, and who loses it: the owner's too.
const ADMIN_LOCK: [&str; 10] = [
    "adminLockEnabled",
    "adminLockAction",
    "adminLockSecurityRoleIds",
    "adminLockNotifyChannelId",
    "adminLockStaffGrantAdmin",
    "burstSuspendEnabled",
    "burstSuspendFastLimit",
    "burstSuspendFastWindowSec",
    "burstSuspendSlowLimit",
    "burstSuspendSlowWindowSec",
];

/// The switches and the numbers left as they are when what is sent isn't one.
const SWITCHES: [&str; 2] = ["spamGroupSlowmodeEnabled", "preventiveSlowmodeEnabled"];
const NUMBERS: [(&str, RangeInclusive<i32>); 8] = [
    // Discord slows a channel down by six hours at most.
    ("spamGroupSlowmodeSeconds", 1..=21_600),
    ("spamGroupSlowmodeMinutes", 1..=1_440),
    ("preventiveSlowmodeMsgThreshold", 3..=200),
    ("preventiveSlowmodeMinUsers", 2..=50),
    ("preventiveSlowmodeWindowSec", 2..=120),
    ("preventiveSlowmodeSeconds", 1..=21_600),
    ("preventiveSlowmodeMinutes", 1..=1_440),
    ("linksLevel", 0..=2),
];

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    if !is_truthy(&body) {
        return Err(refused(StatusCode::BAD_REQUEST, "api.body_missing"));
    }
    let sent = match body {
        Value::Object(sent) => sent,
        _ => Map::new(),
    };
    let answer = change(&engine, &member, sent).await?;
    Ok(Json(answer).into_response())
}

/// Writes the filters `sent`, by the names of the bot. Gives all of them as `config`,
/// and why Discord doesn't have them as `syncWarning`.
pub async fn change(
    engine: &AEngine,
    member: &InGuild,
    mut sent: Map<String, Value>,
) -> Result<Value, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let rights = Sections::of(db, member, AUTOMOD).await?.rights(AUTOMOD);
    if !member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }

    let current = of_server(db, guild_id).await?;
    let known = whole_row(&current);
    sent.retain(|name, _| known.get(name).is_some() && !KEPT.contains(&name.as_str()));
    correct(&mut sent, guild_id);
    check_owner(member, &known, &sent).await?;
    let notified = sent.get("adminLockNotifyChannelId").and_then(Value::as_str);
    let notified =
        notified.filter(|id| !id.is_empty() && known["adminLockNotifyChannelId"] != **id);
    if !are_of_server(guild_id, notified.as_slice(), &[]).await? {
        return Err(refused(StatusCode::BAD_REQUEST, "api.choice_not_on_server"));
    }

    let saved = if sent.is_empty() {
        current
    } else {
        let row = changed_row(&current, &sent)
            .map_err(|_| refused(StatusCode::BAD_REQUEST, "api.payload_invalid"))?;
        row.update(db).await?
    };
    forget_server_at_once(engine, guild_id).await;
    tell_bot(guild_id, NATIVE_AUTOMOD);
    native_rules::copy_filters(engine, guild_id);
    let warning = why_not_on_discord(guild_id).await;

    let details = format!(
        "Verrous de sécurité mis à jour. Anti-spam: {}, Anti-liens: {}, Synchro native: {}",
        saved.spam_enabled, saved.links_enabled, saved.discord_auto_mod_enabled,
    );
    journal::note_by_hand(db, member, "AutoMod", "Mise à jour AutoMod", &details).await;

    let mut answer = json!({ "config": whole_row(&saved) });
    if let Some(warning) = warning {
        answer["syncWarning"] = json!(warning);
    }
    Ok(answer)
}

/// Keeps of what is `sent` what the bot understands.
fn correct(sent: &mut Map<String, Value>, guild_id: &str) {
    sent.retain(|name, value| match name.as_str() {
        "hateSymbolsAction" => value
            .as_str()
            .is_some_and(|action| HATE_ACTIONS.contains(&action)),
        "hateSymbolsAllowed" => value.is_array(),
        name if SWITCHES.contains(&name) => value.is_boolean(),
        name if NUMBERS.iter().any(|(number, _)| *number == name) => value.is_number(),
        _ => true,
    });
    for (name, limits) in NUMBERS {
        if let Some(number) = sent.get_mut(name) {
            let rounded = json!(number.as_f64().unwrap_or_default().round());
            let usual = *limits.start();
            *number = json!(clamped(Some(&rounded), limits, usual));
        }
    }
    if let Some(allowed) = sent.get_mut("hateSymbolsAllowed") {
        let known: Vec<&str> = strings_in(allowed)
            .filter(|id| HATE_SYMBOLS.iter().any(|(symbol, _, _)| symbol == id))
            .collect();
        *allowed = json!(known);
    }
    // Everyone has the role of the server already: it isn't one of the bots.
    if let Some(Value::Array(roles)) = sent.get_mut("antiBotRoleIds") {
        roles.retain(|id| *id != guild_id);
    }
}

/// Refuses who doesn't own the server when what is `sent` changes what only the owner
/// decides. The pages send these settings with the others: the same ones pass.
async fn check_owner(
    member: &InGuild,
    known: &Value,
    sent: &Map<String, Value>,
) -> Result<(), Failure> {
    let changes = |names: &[&str]| {
        names.iter().any(|name| {
            let sent = sent.get(*name);
            sent.is_some_and(|sent| in_order(sent) != in_order(&known[*name]))
        })
    };
    let why = if changes(&BOTS) {
        "api.automod_owner_sets_bots"
    } else if changes(&ADMIN_LOCK) {
        "api.automod_owner_sets_lock"
    } else {
        return Ok(());
    };
    let server = server::server(&member.guild_id).await?;
    let is_owner = (*server)
        .as_ref()
        .is_some_and(|server| server.belongs_to(&member.session.user_id));
    if is_owner {
        Ok(())
    } else {
        Err(refused(StatusCode::FORBIDDEN, why))
    }
}

/// A list says the same in any order.
fn in_order(value: &Value) -> Value {
    let mut value = value.clone();
    if let Value::Array(list) = &mut value {
        list.sort_by_key(ToString::to_string);
    }
    value
}

/// What to tell when the bot can't write the filters in Discord's own AutoMod: they work
/// all the same.
pub(super) async fn why_not_on_discord(guild_id: &str) -> Option<String> {
    match check_reached(guild_id).await {
        Ok(true) => return None,
        Ok(false) => {}
        Err(error) => {
            tracing::warn!(%error, guild_id, "règles AutoMod de Discord illisibles");
        }
    }
    Some(t("api.automod_not_on_discord").into_owned())
}

/// Whether the bot can write the rules of the server's AutoMod.
async fn check_reached(guild_id: &str) -> Result<bool, DiscordError> {
    if !BotReach::on(guild_id).await?.has(MANAGE_GUILD) {
        return Ok(false);
    }
    automod_rules::all(guild_id).await?;
    Ok(true)
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}
