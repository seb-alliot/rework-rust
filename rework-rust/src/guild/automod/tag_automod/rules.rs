//! The rules: the tags a server blocks or allows, by the server
//! they come from or by their text.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{note, tell_changed};
use crate::formulaires::TagRule;
use base::{
    bot::told::tag_automod::check_pattern,
    cache::shared_with_bot::forget_server_at_once,
    common::{
        web::response::Failure,
        writing::format::{iso_date, merged},
    },
};
use entities_protection::tag_automod_rule::{ActiveModel, Column, Entity, Model};
use form_shared::{save_in_row, why_refused};
use guild_core::{access::InGuild, network::data_server};

pub(super) const MOST_RULES: u64 = 100;
const AFTER_A_WAVE: &str = "WAVE";

const ADDED: &str = "Nouvelle règle de l'automod des tags";
const CHANGED: &str = "Règle de l'automod des tags modifiée";
const REMOVED: &str = "Règle de l'automod des tags supprimée";

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.tag_rule_not_found"))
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

async fn find_rule(db: &ADb, data_id: &str, id: &str) -> Result<Model, Failure> {
    let rule = Entity::find_by_id(id)
        .filter(Column::GuildId.eq(data_id))
        .one(db)
        .await?;
    rule.ok_or_else(not_found)
}

/// Adds the rule `sent` from the assistant. Whoever calls it has checked the rights of
/// the member, as for the others.
pub async fn add(
    engine: &AEngine,
    member: &InGuild,
    mut sent: TagRule,
    request: &Page,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    // None of these is a field: the member can't send them.
    sent.add_value("guild_id", &data_id)
        .add_value("enabled", "true")
        .add_value("created_by", &member.session.user_id);
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };
    if form.lacks_role() {
        return Err(refused(&t("api.tag_rule_role_missing")));
    }
    check_written_right(form.regex()).await?;
    let rules = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .count(db)
        .await?;
    if rules >= MOST_RULES {
        let why = tf("api.tag_rule_too_many", &[&MOST_RULES.to_string()]);
        return Err(refused(&why));
    }

    let details = format!(
        "{} ({} {} → {})",
        form.text("name"),
        form.text("effect"),
        form.text("target_type"),
        form.text("action")
    );
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    finish(engine, member, ADDED, &details).await;
    Ok(())
}

/// Saves the rule `id` as the assistant `sent` it.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    mut sent: TagRule,
    request: &Page,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    find_rule(db, &data_id, id).await?;
    save_in_row(sent.forms_mut(), TagRule::NAME, "id", id);
    let form = match ValidationForm::try_form(sent, request).await {
        Ok(form) => form,
        Err(form) => return Err(why_refused(form.forms())),
    };
    check_written_right(form.regex()).await?;

    let name = form.text("name");
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    finish(engine, member, CHANGED, &name).await;
    Ok(())
}

/// Turns the rule `id` on or off.
pub async fn switch(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    is_on: bool,
) -> Result<(), Failure> {
    let data_id = data_server(&engine.db, &member.guild_id).await;
    let mut row: ActiveModel = find_rule(&engine.db, &data_id, id).await?.into();
    row.enabled = Set(is_on);
    let rule = row.update(&engine.db).await?;
    finish(engine, member, CHANGED, &rule.name).await;
    Ok(())
}

/// Keeps the block the rule `id` holds. The bot sets one after a wave, that ends by
/// itself; kept by hand, it stays.
pub async fn keep_block(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let data_id = data_server(&engine.db, &member.guild_id).await;
    let rule = find_rule(&engine.db, &data_id, id).await?;
    let is_after_wave = rule.source == AFTER_A_WAVE;
    let mut row: ActiveModel = rule.into();
    if is_after_wave {
        row.source = Set(TagRule::BY_HAND.to_string());
        row.expires_at = Set(None);
    }
    let rule = row.update(&engine.db).await?;
    finish(engine, member, CHANGED, &rule.name).await;
    Ok(())
}

pub async fn remove(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let rule = find_rule(db, &data_id, id).await?;
    Entity::delete_by_id(id).exec(db).await?;
    finish(engine, member, REMOVED, &rule.name).await;
    Ok(())
}

/// Tells the journal and the bot.
async fn finish(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    note(&engine.db, member, action, details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    tell_changed(&member.guild_id);
}

pub(super) fn rule_as_json(rule: &Model) -> Value {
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
