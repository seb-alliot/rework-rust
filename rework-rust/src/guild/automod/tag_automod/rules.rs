//! The rules: the tags a server blocks or allows, by the server
//! they come from or by their text.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use sea_orm::Condition;
use sea_query::CaseStatement;

use super::{note, tell_changed};
use crate::formulaires::TagRule;
use base_bot::told::tag_automod::check_pattern;
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_protection::tag_automod_rule::{Column, Entity, Model};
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

/// The rule `id` of the server.
fn of_server(data_id: &str, id: &str) -> Condition {
    Condition::all()
        .add(Column::Id.eq(id))
        .add(Column::GuildId.eq(data_id))
}

/// The name of the rule just written, refused when none was.
fn name_in(written: Vec<Model>) -> Result<String, Failure> {
    let rule = written.into_iter().next();
    rule.map(|rule| rule.name).ok_or_else(not_found)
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
    if Entity::find()
        .filter(of_server(&data_id, id))
        .count(db)
        .await?
        == 0
    {
        return Err(not_found());
    }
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
    let changed = Entity::update_many()
        .col_expr(Column::Enabled, Expr::value(is_on))
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(of_server(&data_id, id))
        .exec_with_returning(&engine.db)
        .await?;
    finish(engine, member, CHANGED, &name_in(changed)?).await;
    Ok(())
}

/// Keeps the block the rule `id` holds. The bot sets one after a wave, that ends by
/// itself; kept by hand, it stays.
pub async fn keep_block(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let data_id = data_server(&engine.db, &member.guild_id).await;
    let is_after_wave = || Column::Source.eq(AFTER_A_WAVE);
    let source = CaseStatement::new()
        .case(is_after_wave(), TagRule::BY_HAND)
        .finally(Expr::col(Column::Source));
    let no_end: Option<NaiveDateTime> = None;
    let expires_at = CaseStatement::new()
        .case(is_after_wave(), no_end)
        .finally(Expr::col(Column::ExpiresAt));
    let changed = Entity::update_many()
        .col_expr(Column::Source, source.into())
        .col_expr(Column::ExpiresAt, expires_at.into())
        .col_expr(Column::UpdatedAt, Expr::value(now()))
        .filter(of_server(&data_id, id))
        .exec_with_returning(&engine.db)
        .await?;
    finish(engine, member, CHANGED, &name_in(changed)?).await;
    Ok(())
}

pub async fn remove(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &member.guild_id).await;
    let removed = Entity::delete_many()
        .filter(of_server(&data_id, id))
        .exec_with_returning(db)
        .await?;
    finish(engine, member, REMOVED, &name_in(removed)?).await;
    Ok(())
}

/// Tells the journal and the bot.
async fn finish(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    note(&engine.db, member, action, details).await;
    forget_server_at_once(engine, &member.guild_id).await;
    tell_changed(&member.guild_id);
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownRule<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub enabled: bool,
    pub effect: &'a str,
    pub target_type: &'a str,
    pub target_guild_id: Option<&'a str>,
    pub target_name: Option<&'a str>,
    pub target_icon: Option<&'a str>,
    pub pattern: Option<&'a str>,
    pub match_mode: &'a str,
    pub action: &'a str,
    pub duration_min: Option<i32>,
    pub role_id: Option<&'a str>,
    pub message: Option<&'a str>,
    pub escalate_after_min: Option<i32>,
    pub escalate_action: Option<&'a str>,
    pub escalate_duration_min: Option<i32>,
    pub expires_at: Option<String>,
    pub source: &'a str,
    pub created_by: Option<&'a str>,
    pub created_at: String,
    pub updated_at: String,
}

pub(super) fn shown_rule(rule: &Model) -> ShownRule<'_> {
    ShownRule {
        id: &rule.id,
        guild_id: &rule.guild_id,
        name: &rule.name,
        enabled: rule.enabled,
        effect: &rule.effect,
        target_type: &rule.target_type,
        target_guild_id: rule.target_guild_id.as_deref(),
        target_name: rule.target_name.as_deref(),
        target_icon: rule.target_icon.as_deref(),
        pattern: rule.pattern.as_deref(),
        match_mode: &rule.match_mode,
        action: &rule.action,
        duration_min: rule.duration_min,
        role_id: rule.role_id.as_deref(),
        message: rule.message.as_deref(),
        escalate_after_min: rule.escalate_after_min,
        escalate_action: rule.escalate_action.as_deref(),
        escalate_duration_min: rule.escalate_duration_min,
        expires_at: rule.expires_at.as_ref().map(iso_date),
        source: &rule.source,
        created_by: rule.created_by.as_deref(),
        created_at: iso_date(&rule.created_at),
        updated_at: iso_date(&rule.updated_at),
    }
}
