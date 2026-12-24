//! `/api/dashboard/guilds/{guild_id}/emoji-bans`: the emojis and stickers a
//! server refuses, one by one or all those of another server, each with its
//! own sanction.
//!
//! Searching a server and listing its emojis stay with the bot: it holds in
//! memory the servers it is in, and those Discord lists publicly.
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::AUTOMOD;
use crate::guild::{
    access::{InGuild, Own},
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
    journal,
    network::data_server,
    raid_protection::jail,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::create_or_change,
        format::{is_discord_id, iso_date},
        request::JsonBody,
        response::Failure,
        sent_values::{cut, length, number},
    },
    entities::emoji_ban_rule::{ActiveModel, Column, Entity, Model},
    routes::bot_rust::after_write::{self, tell_bot},
};

const UNICODE: &str = "UNICODE";
/// A custom emoji, one every keyboard has, a sticker, all those of a server.
const KINDS: [&str; 4] = ["EMOJI", UNICODE, "STICKER", "SOURCE_GUILD"];
const SANCTIONS: [&str; 7] = [
    "DELETE", "WARN", "TIMEOUT", "KICK", "SOFTBAN", "BAN", "JAIL",
];
/// The sanctions that may end by themselves.
const LASTING: [&str; 3] = ["TIMEOUT", "BAN", "JAIL"];
/// A year.
const MOST_MINUTES: f64 = 365.0 * 24.0 * 60.0;
const MOST_RULES: u64 = 200;
const LONGEST_KEY: usize = 64;
const LONGEST_NAME: usize = 100;
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

/// What starts with an emoji: a pictogram, a flag, or a digit in its key.
static EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:\p{Extended_Pictographic}|[\x{1F1E6}-\x{1F1FF}]{2}|[0-9#*]\x{FE0F}?\x{20E3})")
        .expect("the pattern is valid")
});

#[derive(Deserialize)]
pub struct RuleInPath {
    id: String,
}

/// An emoji, a sticker or a server to refuse, already checked.
pub struct NewRule {
    pub kind: String,
    pub key: String,
    pub name: Option<String>,
    pub icon_url: Option<String>,
    pub action: String,
    pub duration_min: Option<i32>,
}

/// Refuses a member who may not add or change a rule.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, |rights| rights.can_configure).await
}

/// Refuses a member the section of AutoMod doesn't let do what `needed` tells.
/// The rules apply with the module off too: it doesn't gate them.
async fn enter(db: &ADb, member: &InGuild, needed: fn(Rights) -> bool) -> Result<(), Failure> {
    let rights = Sections::of_any_module(db, member).await?.rights(AUTOMOD);
    if member.access.can_manage_settings() || needed(rights) {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// What identifies the emoji, the sticker or the server; `None` when it can't
/// be one. An emoji is kept without its skin tone nor the mark asking for its
/// colours.
fn key_in(kind: &str, sent: Option<&Value>) -> Option<String> {
    let key = match sent {
        Some(Value::String(key)) => key.trim().to_string(),
        Some(Value::Number(key)) => key.to_string(),
        _ => return None,
    };
    let (key, is_right) = if kind == UNICODE {
        let key: String = key
            .chars()
            .filter(|letter| !matches!(letter, '\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}'))
            .collect();
        let is_emoji = EMOJI.is_match(&key);
        (key, is_emoji)
    } else {
        let is_id = is_discord_id(&key);
        (key, is_id)
    };
    (is_right && length(&key) <= LONGEST_KEY).then_some(key)
}

fn shown(rule: &Model) -> Value {
    json!({
        "id": rule.id,
        "guildId": rule.guild_id,
        "kind": rule.kind,
        "key": rule.key,
        "name": rule.name,
        "iconUrl": rule.icon_url,
        "action": rule.action,
        "durationMin": rule.duration_min,
        "createdBy": rule.created_by,
        "createdAt": iso_date(&rule.created_at),
    })
}

/// `GET /emoji-bans`, the latest rule first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of_any_module(db, &member).await?.rights(AUTOMOD);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(AUTOMOD));
    }
    let data_id = data_server(db, &member.guild_id).await;

    let rules = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_desc(Column::CreatedAt)
        .all(db);
    let (rules, has_jail) = tokio::try_join!(rules, jail::is_set_up(db, &member.guild_id))?;

    let rules: Vec<Value> = rules.iter().map(shown).collect();
    Ok(Json(json!({
        "rules": rules,
        "maxRules": MOST_RULES,
        "sanctions": SANCTIONS,
        "jailConfigured": has_jail,
    }))
    .into_response())
}

/// `POST /emoji-bans`: refuses an emoji, a sticker or a server's, or changes
/// the sanction of one already refused.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_write(db, &member).await?;

    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, why);
    if !body.is_object() {
        return Err(refused(&t("api.payload_invalid")));
    }
    let said = |name: &str| body.get(name).and_then(Value::as_str);
    let Some(kind) = said("kind").filter(|kind| KINDS.contains(kind)) else {
        return Err(refused(&t("api.emoji_ban_kind_invalid")));
    };
    let Some(key) = key_in(kind, body.get("key")) else {
        return Err(refused(&t("api.emoji_ban_invalid")));
    };
    let action = said("action")
        .filter(|action| SANCTIONS.contains(action))
        .unwrap_or("DELETE");
    let minutes = body
        .get("durationMin")
        .filter(|minutes| minutes.is_number() && LASTING.contains(&action));
    let minutes = number(minutes).map(|minutes| minutes.round().clamp(1.0, MOST_MINUTES) as i32);
    let icon = said("iconUrl").filter(|icon| icon.starts_with(DISCORD_IMAGES));

    let rule = NewRule {
        kind: kind.to_string(),
        key,
        name: said("name").map(|name| cut(name, LONGEST_NAME).to_string()),
        icon_url: icon.map(str::to_string),
        action: action.to_string(),
        duration_min: minutes,
    };
    let rule = write(&engine, &member, rule).await?;
    Ok((StatusCode::CREATED, Json(json!({ "rule": shown(&rule) }))).into_response())
}

/// Saves `rule`, in place of the one of the same key.
pub async fn write(engine: &AEngine, member: &InGuild, rule: NewRule) -> Result<Model, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let of_server = || Entity::find().filter(Column::GuildId.eq(data_id.as_str()));
    let known: Option<String> = of_server()
        .select_only()
        .column(Column::Id)
        .filter(Column::Kind.eq(rule.kind.as_str()))
        .filter(Column::Key.eq(rule.key.as_str()))
        .into_tuple()
        .one(db)
        .await?;
    if known.is_none() && of_server().count(db).await? >= MOST_RULES {
        let most = MOST_RULES.to_string();
        let why = tf("api.emoji_ban_too_many", &[most.as_str()]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let row = ActiveModel {
        name: Set(rule.name),
        icon_url: Set(rule.icon_url),
        action: Set(rule.action),
        duration_min: Set(rule.duration_min),
        ..Default::default()
    };
    let rule = if let Some(id) = known {
        // Who refused it first stays.
        ActiveModel { id: Set(id), ..row }.update(db).await?
    } else {
        let row = ActiveModel {
            guild_id: Set(data_id.clone()),
            kind: Set(rule.kind),
            key: Set(rule.key),
            created_by: Set(Some(member.session.user_id.clone())),
            ..row
        };
        create_or_change(db, row, &[Column::GuildId, Column::Kind, Column::Key]).await?
    };

    forget_server_at_once(engine, &member.guild_id).await;
    // The bot keeps the rules in memory, and tells the pages open.
    tell_bot(&member.guild_id, after_write::EMOJI_BANS);
    let name = rule.name.as_deref().unwrap_or(&rule.key);
    let entry = journal::Entry {
        module: "AutoMod",
        action: "Emoji ou sticker interdit",
        details: &format!("{} {name} → {}", rule.kind, rule.action),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
    Ok(rule)
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { id }): Path<RuleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, |rights| rights.can_delete).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let rule: Option<(String, Option<String>, String)> = Entity::find()
        .select_only()
        .columns([Column::Kind, Column::Name, Column::Key])
        .filter(Column::Id.eq(id.as_str()))
        .filter(Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    let Some((kind, name, key)) = rule else {
        let why = t("api.emoji_ban_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    Entity::delete_many()
        .filter(Column::Id.eq(id))
        .exec(db)
        .await?;

    forget_server_at_once(&engine, &member.guild_id).await;
    // The bot keeps the rules in memory, and tells the pages open.
    tell_bot(&member.guild_id, after_write::EMOJI_BANS);
    let entry = journal::Entry {
        module: "AutoMod",
        action: "Emoji ou sticker autorisé à nouveau",
        details: &format!("{kind} {}", name.unwrap_or(key)),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
