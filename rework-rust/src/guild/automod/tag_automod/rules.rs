//! `/tag-automod/rules`: the tags a server blocks or allows, by the server
//! they come from or by their text.
use runique::prelude::serde_json::{Map, Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{
    Doing, SANCTION_MINUTES, action, discord_id, enter, note, one_of, settings::LONGEST_TAG,
    tell_changed, whole_or_none,
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        format::{iso_date, merged},
        request::JsonBody,
        response::Failure,
        sent_values::{cut, is_truthy, length, text},
    },
    entities::tag_automod_rule::{ActiveModel, Column, Entity, Model},
    guild::{access::Own, network::data_server},
    routes::bot_rust::tag_automod::check_pattern,
};

pub(super) const MOST_RULES: u64 = 100;
const LONGEST_NAME: usize = 80;
const LONGEST_SERVER_NAME: usize = 100;
const LONGEST_MESSAGE: usize = 1500;
const LONGEST_REGEX: usize = 100;
/// A week at most before the bot checks whether the tag is still displayed.
const MINUTES_BEFORE_ESCALATION: std::ops::RangeInclusive<i32> = 1..=7 * 24 * 60;

const EFFECTS: [&str; 2] = ["BLOCK", "ALLOW"];
const TARGETS: [&str; 2] = ["SERVER", "TEXT"];
const MATCH_MODES: [&str; 3] = ["EXACT", "CONTAINS", "REGEX"];
/// Where a member may say a rule comes from. `WAVE` is the bot's alone.
const SOURCES: [&str; 2] = ["MANUAL", "TEMPLATE"];
const BY_HAND: &str = "MANUAL";
const AFTER_A_WAVE: &str = "WAVE";

/// The only place a server icon is accepted from.
const DISCORD_IMAGES: &str = "https://cdn.discordapp.com/";

#[derive(Deserialize)]
pub struct RuleInPath {
    id: String,
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.tag_rule_not_found"))
}

/// What was sent about a rule. A new one is read whole, and takes the usual
/// value of what is missing; a change only touches what it names.
struct Sent<'a> {
    fields: &'a Map<String, Value>,
    is_new: bool,
}

impl Sent<'_> {
    fn get(&self, name: &str) -> Option<&Value> {
        self.fields.get(name)
    }

    /// Whether `name` is to be written: always for a new rule.
    fn settles(&self, name: &str) -> bool {
        self.is_new || self.fields.contains_key(name)
    }

    /// Writes the rule in `row`. Returns the regular expression it holds, for
    /// the bot to check: it is the one that runs it.
    fn write(&self, row: &mut ActiveModel) -> Result<Option<String>, Failure> {
        if self.settles("name") {
            let name = cut(text(self.get("name")), LONGEST_NAME);
            if name.is_empty() {
                return Err(refused(&t("api.tag_rule_name_missing")));
            }
            row.name = Set(name.to_string());
        }
        if let Some(enabled) = self.get("enabled") {
            row.enabled = Set(is_truthy(enabled));
        }
        if self.settles("effect") {
            let effect = self.get("effect").and_then(|sent| one_of(sent, &EFFECTS));
            row.effect = Set(effect.unwrap_or(EFFECTS[0]).to_string());
        }
        let regex = if self.settles("targetType") {
            self.write_target(row)?
        } else {
            None
        };
        self.write_response(row)?;
        if let Some(source) = self.get("source") {
            let source = one_of(source, &SOURCES).unwrap_or(BY_HAND);
            row.source = Set(source.to_string());
        }
        Ok(regex)
    }

    /// The tags the rule is about: those of a server, or those a text matches.
    fn write_target(&self, row: &mut ActiveModel) -> Result<Option<String>, Failure> {
        let Some(target) = self
            .get("targetType")
            .and_then(|sent| one_of(sent, &TARGETS))
        else {
            return Err(refused(&t("api.tag_rule_target_missing")));
        };
        row.target_type = Set(target.to_string());
        if target == "SERVER" {
            let Some(server) = self.get("targetGuildId").and_then(discord_id) else {
                return Err(refused(&t("api.tag_rule_server_invalid")));
            };
            let name = self.get("targetName").and_then(Value::as_str);
            let icon = self.get("targetIcon").and_then(Value::as_str);
            row.target_guild_id = Set(Some(server.to_string()));
            row.target_name = Set(name.map(|name| cut(name, LONGEST_SERVER_NAME).to_string()));
            row.target_icon = Set(icon
                .filter(|icon| icon.starts_with(DISCORD_IMAGES))
                .map(str::to_string));
            row.pattern = Set(None);
            return Ok(None);
        }

        let pattern = text(self.get("pattern"));
        if pattern.is_empty() {
            return Err(refused(&t("api.tag_rule_pattern_missing")));
        }
        let mode = self
            .get("matchMode")
            .and_then(|sent| one_of(sent, &MATCH_MODES));
        let mode = mode.unwrap_or(MATCH_MODES[0]);
        let is_regex = mode == "REGEX";
        let longest = if is_regex { LONGEST_REGEX } else { LONGEST_TAG };
        if length(pattern) > longest {
            let why = tf("api.tag_rule_pattern_too_long", &[&longest.to_string()]);
            return Err(refused(&why));
        }
        row.pattern = Set(Some(pattern.to_string()));
        row.match_mode = Set(mode.to_string());
        row.target_guild_id = Set(None);
        Ok(is_regex.then(|| pattern.to_string()))
    }

    /// What the bot does to a member wearing such a tag, and what it does
    /// next when the tag stays.
    fn write_response(&self, row: &mut ActiveModel) -> Result<(), Failure> {
        let mut chosen = None;
        if self.settles("action") {
            let action = self.get("action").and_then(action);
            let action = action.unwrap_or(super::MILDEST_ACTION);
            row.action = Set(action.to_string());
            chosen = Some(action);
        }
        if let Some(minutes) = self.get("durationMin") {
            row.duration_min = Set(whole_or_none(minutes, &SANCTION_MINUTES).flatten());
        }
        let mut role = None;
        if let Some(sent) = self.get("roleId") {
            role = discord_id(sent);
            row.role_id = Set(role.map(str::to_string));
        }
        if self.is_new && chosen == Some("ROLE") && role.is_none() {
            return Err(refused(&t("api.tag_rule_role_missing")));
        }
        if let Some(message) = self.get("message") {
            let message = message
                .as_str()
                .filter(|message| !message.trim().is_empty());
            row.message = Set(message.map(|message| cut(message, LONGEST_MESSAGE).to_string()));
        }
        if let Some(minutes) = self.get("escalateAfterMin") {
            let minutes = whole_or_none(minutes, &MINUTES_BEFORE_ESCALATION);
            row.escalate_after_min = Set(minutes.flatten());
        }
        if let Some(sent) = self.get("escalateAction") {
            row.escalate_action = Set(action(sent).map(str::to_string));
        }
        if let Some(minutes) = self.get("escalateDurationMin") {
            let minutes = whole_or_none(minutes, &SANCTION_MINUTES);
            row.escalate_duration_min = Set(minutes.flatten());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct Checked {
    valid: bool,
}

/// Refuses a regular expression the bot can't read: its engine runs the rule,
/// so it alone tells.
async fn check_written_right(regex: Option<String>) -> Result<(), Failure> {
    let Some(pattern) = regex else {
        return Ok(());
    };
    let sent = json!({ "pattern": pattern });
    let checked: Result<Checked, String> = check_pattern(&sent).await;
    match checked {
        Ok(Checked { valid: true }) => Ok(()),
        Ok(Checked { valid: false }) => Err(refused(&t("api.tag_rule_regex_invalid"))),
        Err(why) => {
            tracing::warn!(why, "vérification d'une expression régulière impossible");
            let why = t("api.tag_rule_check_unavailable");
            Err(Failure::refused(StatusCode::SERVICE_UNAVAILABLE, &why))
        }
    }
}

async fn found(db: &ADb, data_id: &str, id: &str) -> Result<Model, Failure> {
    let rule = Entity::find_by_id(id)
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    rule.ok_or_else(not_found)
}

/// `POST /tag-automod/rules`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let rules = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .count(db)
        .await?;

    let nothing = Map::new();
    let sent = Sent {
        fields: body.as_object().unwrap_or(&nothing),
        is_new: true,
    };
    let mut row = ActiveModel {
        guild_id: Set(data_id),
        enabled: Set(true),
        match_mode: Set(MATCH_MODES[0].to_string()),
        source: Set(BY_HAND.to_string()),
        created_by: Set(Some(member.session.user_id.clone())),
        ..Default::default()
    };
    let regex = sent.write(&mut row)?;

    check_written_right(regex).await?;
    if rules >= MOST_RULES {
        let why = tf("api.tag_rule_too_many", &[&MOST_RULES.to_string()]);
        return Err(refused(&why));
    }

    let rule = row.insert(db).await?;

    let details = format!(
        "{} ({} {} → {})",
        rule.name, rule.effect, rule.target_type, rule.action
    );
    note(
        db,
        &member,
        "Nouvelle règle de l'automod des tags",
        &details,
    )
    .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    tell_changed(&member.guild_id);
    Ok((StatusCode::CREATED, Json(json!({ "rule": shown(&rule) }))).into_response())
}

/// `PATCH /tag-automod/rules/{id}`.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { id }): Path<RuleInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let rule = found(db, &data_id, &id).await?;

    let nothing = Map::new();
    let sent = Sent {
        fields: body.as_object().unwrap_or(&nothing),
        is_new: false,
    };
    // A block the bot set after a wave ends by itself; kept by hand, it stays.
    let is_kept = rule.source == AFTER_A_WAVE && sent.get("permanent") == Some(&Value::Bool(true));
    let mut row: ActiveModel = rule.into();
    let regex = sent.write(&mut row)?;
    if is_kept {
        row.source = Set(BY_HAND.to_string());
        row.expires_at = Set(None);
    }

    check_written_right(regex).await?;

    let rule = row.update(db).await?;

    note(
        db,
        &member,
        "Règle de l'automod des tags modifiée",
        &rule.name,
    )
    .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    tell_changed(&member.guild_id);
    Ok(Json(json!({ "rule": shown(&rule) })).into_response())
}

/// `DELETE /tag-automod/rules/{id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(RuleInPath { id }): Path<RuleInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Removing).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let rule = found(db, &data_id, &id).await?;

    Entity::delete_by_id(id).exec(db).await?;

    note(
        db,
        &member,
        "Règle de l'automod des tags supprimée",
        &rule.name,
    )
    .await;
    forget_server_at_once(&engine, &member.guild_id).await;
    tell_changed(&member.guild_id);
    Ok(Json(json!({ "ok": true })).into_response())
}

pub(super) fn shown(rule: &Model) -> Value {
    merged([
        json!({
            "id": rule.id,
            "guildId": rule.guild_id,
            "name": rule.name,
            "enabled": rule.enabled,
            "effect": rule.effect,
            "targetType": rule.target_type,
            "targetGuildId": rule.target_guild_id,
            "targetName": rule.target_name,
            "targetIcon": rule.target_icon,
            "pattern": rule.pattern,
            "matchMode": rule.match_mode,
        }),
        json!({
            "action": rule.action,
            "durationMin": rule.duration_min,
            "roleId": rule.role_id,
            "message": rule.message,
            "escalateAfterMin": rule.escalate_after_min,
            "escalateAction": rule.escalate_action,
            "escalateDurationMin": rule.escalate_duration_min,
            "expiresAt": rule.expires_at.as_ref().map(iso_date),
            "source": rule.source,
            "createdBy": rule.created_by,
            "createdAt": iso_date(&rule.created_at),
            "updatedAt": iso_date(&rule.updated_at),
        }),
    ])
}
