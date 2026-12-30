//! `/api/dashboard/guilds/{guild_id}/emoji-bans`: the emojis and stickers a
//! server refuses, one by one or all those of another server, each with its
//! own sanction.
pub mod other_servers;

use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
};

use runique::sea_orm::Condition;
use sea_query::Func;

use super::AUTOMOD;
use crate::formulaires::{NewEmojiBan, emoji_ban as rules};
use base_bot::told::after_write::{self, tell_bot};
use base_database::db::create_or_change;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, number},
};
use entities_protection::emoji_ban_rule::{ActiveModel, Column, Entity, Model};
use guild_core::{
    access::{InGuild, Own},
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
    journal,
    network::data_server,
};
use guild_raid_protection::jail;

pub const MOST_RULES: u64 = 200;

#[derive(Deserialize)]
pub struct RuleInPath {
    id: String,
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

/// The key as JSON gives it: some send an identifier as a number.
fn key_in(kind: &str, sent: Option<&Value>) -> Option<String> {
    match sent? {
        Value::String(key) => rules::key_in(kind, key),
        Value::Number(key) => rules::key_in(kind, &key.to_string()),
        _ => None,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRule<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub kind: &'a str,
    pub key: &'a str,
    pub name: Option<&'a str>,
    pub icon_url: Option<&'a str>,
    pub action: &'a str,
    pub duration_min: Option<i32>,
    pub created_by: Option<&'a str>,
    pub created_at: String,
}

fn shown_rule(rule: &Model) -> ShownRule<'_> {
    ShownRule {
        id: &rule.id,
        guild_id: &rule.guild_id,
        kind: &rule.kind,
        key: &rule.key,
        name: rule.name.as_deref(),
        icon_url: rule.icon_url.as_deref(),
        action: &rule.action,
        duration_min: rule.duration_min,
        created_by: rule.created_by.as_deref(),
        created_at: iso_date(&rule.created_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmojiBansAnswer<'a> {
    pub rules: Vec<ShownRule<'a>>,
    pub max_rules: u64,
    pub sanctions: [&'static str; 7],
    pub jail_configured: bool,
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

    let rules = search!(Entity => GuildId eq data_id, desc CreatedAt).all(db);
    let (rules, has_jail) = tokio::try_join!(rules, jail::is_set_up(db, &member.guild_id))?;

    let rules: Vec<_> = rules.iter().map(shown_rule).collect();
    Ok(Json(EmojiBansAnswer {
        rules,
        max_rules: MOST_RULES,
        sanctions: rules::SANCTIONS,
        jail_configured: has_jail,
    })
    .into_response())
}

#[derive(Serialize)]
pub struct RuleAnswer<'a> {
    pub rule: ShownRule<'a>,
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
    let Some(kind) = said("kind").filter(|kind| rules::KINDS.contains(kind)) else {
        return Err(refused(&t("api.emoji_ban_kind_invalid")));
    };
    let Some(key) = key_in(kind, body.get("key")) else {
        return Err(refused(&t("api.emoji_ban_invalid")));
    };
    let action = said("action")
        .filter(|action| rules::SANCTIONS.contains(action))
        .unwrap_or(rules::SANCTIONS[0]);
    let minutes = body
        .get("durationMin")
        .filter(|minutes| minutes.is_number() && rules::LASTING.contains(&action));
    let minutes = number(minutes)
        .map(|minutes| minutes.round().clamp(1.0, f64::from(rules::MOST_MINUTES)) as i32);
    let icon = said("iconUrl").filter(|icon| icon.starts_with(rules::DISCORD_IMAGES));

    let rule = NewEmojiBan {
        kind: kind.to_string(),
        key,
        name: said("name").map(|name| cut_text(name, rules::LONGEST_NAME).to_string()),
        icon_url: icon.map(str::to_string),
        action: action.to_string(),
        duration_min: minutes,
    };
    let rule = save_ban(&engine, &member, rule).await?;
    Ok((
        StatusCode::CREATED,
        Json(RuleAnswer {
            rule: shown_rule(&rule),
        }),
    )
        .into_response())
}

/// Saves `rule`, in place of the one of the same key.
pub async fn save_ban(
    engine: &AEngine,
    member: &InGuild,
    rule: NewEmojiBan,
) -> Result<Model, Failure> {
    let user_id = &member.session.user_id;
    let Some(rule) = put(engine, &member.guild_id, user_id, rule).await? else {
        let most = MOST_RULES.to_string();
        let why = tf("api.emoji_ban_too_many", &[most.as_str()]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let name = rule.name.as_deref().unwrap_or(&rule.key);
    let entry = journal::Entry {
        module: "AutoMod",
        action: "Emoji ou sticker interdit",
        details: &format!("{} {name} → {}", rule.kind, rule.action),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    Ok(rule)
}

/// [`save_ban`] for a member who was let in already, without the journal of the dashboard.
/// `None` when the server has as many rules as it may.
pub async fn put(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    rule: NewEmojiBan,
) -> Result<Option<Model>, DbErr> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let of_same_key = Condition::all()
        .add(Column::Kind.eq(rule.kind.as_str()))
        .add(Column::Key.eq(rule.key.as_str()));
    // One rule at most has this key.
    let known = Func::max(Expr::col(Column::Id)).filter(of_same_key);
    let found: Option<(i64, Option<String>)> = Entity::find()
        .select_only()
        .column_as(Column::Id.count(), "rules")
        .expr_as(known, "known")
        .filter(Column::GuildId.eq(data_id.as_str()))
        .into_tuple()
        .one(db)
        .await?;
    let (rules, known) = found.unwrap_or_default();
    if known.is_none() && rules >= MOST_RULES as i64 {
        return Ok(None);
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
            created_by: Set(Some(user_id.to_string())),
            ..row
        };
        create_or_change(db, row, &[Column::GuildId, Column::Kind, Column::Key]).await?
    };

    forget_server_at_once(engine, guild_id).await;
    // The bot keeps the rules in memory, and tells the pages open.
    tell_bot(guild_id, after_write::EMOJI_BANS);
    Ok(Some(rule))
}

pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { id }): Path<RuleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, |rights| rights.can_delete).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let removed = Entity::delete_many()
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.eq(data_id))
        .exec_with_returning(db)
        .await?;
    let Some(rule) = removed.into_iter().next() else {
        let why = t("api.emoji_ban_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    forget_server_at_once(&engine, &member.guild_id).await;
    // The bot keeps the rules in memory, and tells the pages open.
    tell_bot(&member.guild_id, after_write::EMOJI_BANS);
    let entry = journal::Entry {
        module: "AutoMod",
        action: "Emoji ou sticker autorisé à nouveau",
        details: &format!("{} {}", rule.kind, rule.name.unwrap_or(rule.key)),
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
