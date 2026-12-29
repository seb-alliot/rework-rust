//! The files a channel or a category accepts or
//! refuses, when they aren't those of the whole server.
use std::collections::BTreeMap;

use runique::{
    prelude::{serde_json::Value, *},
    translation::{t, tf},
    utils::aliases::ADb,
};

use crate::{Doing, answer_of, enter};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::{db::create_or_change, whole_row::whole_row};
use base_discord::server_content::server::{self, kind};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::strings_in, sent_values::text};
use entities_protection::file_filter_rule::{ActiveModel, Column, Entity, Model};
use forms_file_filters::{
    NewFileRule,
    file_lists::{GROUPS, extensions_in},
};
use guild_core::{
    access::{InGuild, Own},
    network::data_server,
};

const MOST_RULES: usize = 20;

/// Refuses a member who may not give a rule.
pub async fn check_write(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member, Doing::Writing).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RulesAnswer {
    rules: Vec<Value>,
    /// The extensions of each group.
    groups: BTreeMap<&'static str, &'static [&'static str]>,
    max_rules: usize,
}

/// `GET /raid-protection/file-rules`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let rules = search!(Entity => GuildId eq data_id, asc CreatedAt)
        .all(db)
        .await?;

    let answer = RulesAnswer {
        rules: rules.iter().map(whole_row).collect(),
        groups: BTreeMap::from(GROUPS),
        max_rules: MOST_RULES,
    };
    Ok(Json(answer).into_response())
}

#[derive(Deserialize)]
pub struct RuleInPath {
    rule_id: String,
}

/// `POST /raid-protection/file-rules`: `{ targetId, mode, groups, extensions }`
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    check_write(&engine.db, &member).await?;
    let groups = strings_in(&sent["groups"]);
    let groups = groups.filter(|group| GROUPS.iter().any(|(known, _)| known == group));
    let extensions = match &sent["extensions"] {
        Value::String(typed) => typed.clone(),
        listed => strings_in(listed).collect::<Vec<_>>().join(","),
    };
    let rule = NewFileRule {
        target_id: text(sent.get("targetId")).to_string(),
        is_whitelist: sent["mode"] == "WHITELIST",
        groups: groups.map(str::to_string).collect(),
        extensions: extensions_in(&extensions),
    };
    let saved = save_rule(&engine, &member, rule).await?;
    Ok(answer_of("rule", whole_row(&saved)))
}

/// `DELETE /raid-protection/file-rules/{rule_id}`
pub async fn send_removal(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { rule_id }): Path<RuleInPath>,
) -> Result<Response, Failure> {
    remove(&engine, &member, &rule_id).await?;
    Ok(answer_of("success", true))
}

/// Whether the server has the channel `id`, and whether it is a category. One
/// created since the server was last read is asked for again.
async fn is_category(guild_id: &str, id: &str) -> Result<Option<bool>, Failure> {
    let known = server::server(guild_id).await?;
    if let Some(channel) = (*known).as_ref().and_then(|server| server.channel(id)) {
        return Ok(Some(channel.kind == kind::CATEGORY));
    }
    let server = server::ask_server(guild_id).await?;
    let channel = server.as_ref().and_then(|server| server.channel(id));
    Ok(channel.map(|channel| channel.kind == kind::CATEGORY))
}

/// Gives a channel or a category its rule, or changes the one it has. After
/// `check_write`.
pub async fn save_rule(
    engine: &AEngine,
    member: &InGuild,
    rule: NewFileRule,
) -> Result<Model, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;

    let target = if rule.target_id.is_empty() {
        None
    } else {
        is_category(guild_id, &rule.target_id).await?
    };
    let Some(is_category) = target else {
        let why = t("api.file_rule_channel_not_found");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let ruled: Vec<String> = search!(Entity => GuildId eq data_id.as_str())
        .into_select()
        .select_only()
        .column(Column::TargetId)
        .into_tuple()
        .all(db)
        .await?;
    if ruled.len() >= MOST_RULES && !ruled.contains(&rule.target_id) {
        let why = tf("api.file_rule_too_many", &[&MOST_RULES.to_string()]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let row = ActiveModel {
        guild_id: Set(data_id),
        target_id: Set(rule.target_id),
        target_type: Set(if is_category { "CATEGORY" } else { "CHANNEL" }.to_string()),
        mode: Set(if rule.is_whitelist {
            "WHITELIST"
        } else {
            "BLACKLIST"
        }
        .to_string()),
        groups: Set(Some(rule.groups)),
        extensions: Set(Some(rule.extensions)),
        ..Default::default()
    };
    let saved = create_or_change(db, row, &[Column::GuildId, Column::TargetId]).await?;

    // The bot keeps the rules for a minute.
    forget_server_at_once(engine, guild_id).await;
    Ok(saved)
}

/// Takes out the rule `rule_id`: one already gone isn't an error.
pub async fn remove(engine: &AEngine, member: &InGuild, rule_id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    enter(db, member, Doing::Removing).await?;
    let data_id = data_server(db, &member.guild_id).await;

    Entity::delete_many()
        .filter(Column::Id.eq(rule_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;

    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}
