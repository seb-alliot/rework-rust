//! `PATCH /nickname-moderation`: changes the settings sent, and leaves the others.
// Bot: modules/nickname-moderation.ts.
use runique::sea_orm::ActiveValue;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::{t, tf},
};

use super::check_write;
use base_bot::told::after_write::{NICKNAME_MODERATION, tell_bot};
use base_database::db::set_if_present;
use base_redis::{native_rules, shared_with_bot::forget_server_at_once};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::is_discord_id;
use entities_protection::banned_word;
use entities_servers::guild;
use guild_core::{
    access::{InGuild, Own},
    journal,
    network::data_server,
    save as save_server,
};

/// The most nicknames let through, and the most members never checked.
const MOST: usize = 250;
const LONGEST_NICKNAME: usize = 32;

/// The settings sent, and the column of each as the journal names it.
const COLUMNS: [(&str, &str); 9] = [
    ("enabled", "autoNicknameModerationEnabled"),
    ("onJoin", "nickModOnJoin"),
    ("onUpdate", "nickModOnUpdate"),
    ("checkInvisible", "nickModCheckInvisible"),
    ("checkGlobal", "nickModCheckGlobal"),
    ("checkCustom", "nickModCheckCustom"),
    ("discordAutoModSync", "nickModDiscordAutoModSync"),
    (WHITELIST, "nicknameModerationWhitelist"),
    (BYPASS, "nicknameModerationBypass"),
];
const WHITELIST: &str = "whitelist";
const BYPASS: &str = "bypass";

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    save(&engine, &member, &sent).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

pub async fn save(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<(), Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    check_write(db, member).await?;
    let sent = sent.as_object();
    let sent = sent.ok_or_else(|| refused(&t("api.payload_invalid")))?;
    let is_known = |name: &String| COLUMNS.iter().any(|(known, _)| known == name);
    let unknown: Vec<&str> = sent
        .keys()
        .filter(|name| !is_known(name))
        .map(String::as_str)
        .collect();
    if !unknown.is_empty() {
        return Err(refused(&tf("api.fields_unknown", &[unknown.join(", ")])));
    }
    if sent.is_empty() {
        return Err(refused(&t("api.nothing_to_update")));
    }
    let whitelist = listed(sent, WHITELIST, |name| name.trim().to_lowercase())?;
    if let Some(nicknames) = &whitelist {
        check_nicknames(db, guild_id, nicknames).await?;
    }
    let bypass = listed(sent, BYPASS, |id| id.trim().to_string())?;
    if let Some(members) = &bypass {
        if members.len() > MOST {
            return Err(refused(&t("api.nicknames_bypass_too_many")));
        }
        if !members.iter().all(|id| is_discord_id(id)) {
            return Err(refused(&t("api.nicknames_bypass_invalid")));
        }
    }
    let changes = guild::ActiveModel {
        auto_nickname_moderation_enabled: switch(sent, "enabled")?,
        nick_mod_on_join: switch(sent, "onJoin")?,
        nick_mod_on_update: switch(sent, "onUpdate")?,
        nick_mod_check_invisible: switch(sent, "checkInvisible")?,
        nick_mod_check_global: switch(sent, "checkGlobal")?,
        nick_mod_check_custom: switch(sent, "checkCustom")?,
        nick_mod_discord_auto_mod_sync: switch(sent, "discordAutoModSync")?,
        nickname_moderation_whitelist: set_if_present(whitelist.map(Some)),
        nickname_moderation_bypass: set_if_present(bypass.map(Some)),
        ..Default::default()
    };
    save_server(db, guild_id, changes).await?;

    forget_server_at_once(engine, guild_id).await;
    // It keeps these settings in memory, copies them to Discord's AutoMod and tells the
    // pages open.
    tell_bot(guild_id, NICKNAME_MODERATION);
    native_rules::copy_nicknames(engine, guild_id);
    let changed = COLUMNS.iter().filter(|(name, _)| sent.contains_key(*name));
    let changed: Vec<&str> = changed.map(|(_, column)| *column).collect();
    let details = format!("Modifications appliquées: {}", changed.join(", "));
    let action = "Mise à jour modération pseudos";
    journal::note_by_hand(db, member, "Modération des pseudos", action, &details).await;
    Ok(())
}

fn switch(sent: &Map<String, Value>, name: &str) -> Result<ActiveValue<bool>, Failure> {
    match sent.get(name) {
        None => Ok(ActiveValue::NotSet),
        Some(Value::Bool(is_on)) => Ok(Set(*is_on)),
        Some(_) => Err(refused(&tf("api.field_not_switch", &[name]))),
    }
}

/// The list `name` as `cleaned` leaves each item, once each and without the empty ones.
fn listed(
    sent: &Map<String, Value>,
    name: &str,
    cleaned: fn(&str) -> String,
) -> Result<Option<Vec<String>>, Failure> {
    let Some(items) = sent.get(name) else {
        return Ok(None);
    };
    let malformed = || refused(&tf("api.field_not_texts", &[name]));
    let mut kept: Vec<String> = Vec::new();
    for item in items.as_array().ok_or_else(malformed)? {
        let item = cleaned(item.as_str().ok_or_else(malformed)?);
        if !item.is_empty() && !kept.contains(&item) {
            kept.push(item);
        }
    }
    Ok(Some(kept))
}

/// Refuses a nickname the server bans as a word.
async fn check_nicknames(db: &ADb, guild_id: &str, nicknames: &[String]) -> Result<(), Failure> {
    if nicknames.len() > MOST {
        return Err(refused(&t("api.nicknames_allowed_too_many")));
    }
    let is_long = |name: &String| name.encode_utf16().count() > LONGEST_NICKNAME;
    if nicknames.iter().any(is_long) {
        return Err(refused(&t("api.nicknames_allowed_too_long")));
    }
    let data_id = data_server(db, guild_id).await;
    let banned: Vec<String> = search!(banned_word::Entity => GuildId eq data_id, Enabled eq true)
        .into_select()
        .select_only()
        .column(banned_word::Column::Word)
        .into_tuple()
        .all(db)
        .await?;
    let banned: HashSet<String> = banned
        .iter()
        .map(|word| word.trim().to_lowercase())
        .collect();
    let both = nicknames.iter().filter(|name| banned.contains(*name));
    let both: Vec<&str> = both.map(String::as_str).collect();
    if both.is_empty() {
        return Ok(());
    }
    Err(refused(&tf(
        "api.nicknames_allowed_banned",
        &[both.join(", ")],
    )))
}
