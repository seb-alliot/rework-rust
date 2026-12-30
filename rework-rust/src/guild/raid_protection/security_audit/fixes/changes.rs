//! What each fix changes, on Discord or in the settings of the bot.
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Map, Value},
        *,
    },
};

use crate::{
    security_audit::{
        Audited,
        permissions::DANGEROUS,
        protections::{AUTO_MOD, RAID, SERVER},
        report::{Fix, Payload, listed},
    },
    settings,
};
use base_bot::told::after_write::{NATIVE_AUTOMOD, tell_bot};
use base_database::whole_row::changed_row;
use base_discord::{
    rights::reach::BotReach,
    server_content::{
        role_changes::{self, RoleSettings},
        server_settings::{self, ServerSettings},
    },
};
use base_redis::{native_rules, shared_with_bot::forget_server_at_once};
use base_web::response::Failure;
use entities_protection::auto_mod_config as auto_mod;
use entities_servers::guild;

const MOST_NAMES: usize = 6;

/// Makes one fix: what was done, or why it wasn't.
pub(super) async fn apply(
    engine: &AEngine,
    audited: &Audited,
    fix: &Fix,
    reason: &str,
) -> Result<String, String> {
    let report = &audited.report;
    let done = match (fix.action, &fix.payload) {
        (RAID | AUTO_MOD | SERVER, Some(Payload::Field { field })) => {
            let said = if fix.action == AUTO_MOD {
                "outcome_automod"
            } else {
                "outcome_module"
            };
            let turned = turn_on(engine, audited.read.server.id(), fix.action, field).await;
            turned.map(|()| Ok(report.say_with(said, &[("field", field)])))
        }
        ("discord_setting", Some(Payload::Setting { setting, value })) => {
            let changed = set(audited.read.server.id(), setting, *value, reason).await;
            changed.map(|()| Ok(report.say("outcome_setting")))
        }
        ("disable_widget", _) => {
            let off = server_settings::disable_widget(audited.read.server.id(), reason).await;
            off.map_err(Failure::from)
                .map(|()| Ok(report.say("outcome_widget")))
        }
        ("unmention_roles", Some(Payload::Roles { role_ids })) => {
            unmention(audited, role_ids, reason).await
        }
        ("strip_everyone_permissions", _) => strip_everyone(audited, reason).await,
        _ => Ok(Err(report.say("outcome_unknown"))),
    };
    done.unwrap_or_else(|why| {
        tracing::warn!(?why, action = fix.action, "correctif d'audit en échec");
        Err(why.said().unwrap_or_else(|| report.say("outcome_failed")))
    })
}

/// Turns on one of the bot's own protections. The names come from the audit alone.
async fn turn_on(
    engine: &AEngine,
    guild_id: &str,
    action: &str,
    field: &str,
) -> Result<(), Failure> {
    let db = &engine.db;
    let on = Map::from_iter([(field.to_string(), Value::Bool(true))]);
    match action {
        RAID => {
            let row = settings::of_server(db, guild_id).await?;
            changed_row(&row, &on)?.update(db).await?;
        }
        AUTO_MOD => {
            let row = filters_of(db, guild_id).await?;
            changed_row(&row, &on)?.update(db).await?;
        }
        _ => {
            let row = search!(guild::Entity => Id eq guild_id).first(db).await?;
            let row = row.ok_or_else(|| DbErr::RecordNotFound(format!("guilds {guild_id}")))?;
            changed_row(&row, &on)?.update(db).await?;
        }
    }
    forget_server_at_once(engine, guild_id).await;
    if action == AUTO_MOD {
        tell_bot(guild_id, NATIVE_AUTOMOD);
        native_rules::copy_filters(engine, guild_id);
    }
    Ok(())
}

/// The filters of messages, written with their usual settings the first time.
async fn filters_of(db: &ADb, guild_id: &str) -> Result<auto_mod::Model, DbErr> {
    let first = auto_mod::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        ..Default::default()
    };
    auto_mod::Entity::insert_many([first])
        .on_conflict_do_nothing()
        .exec_without_returning(db)
        .await?;
    search!(auto_mod::Entity => GuildId eq guild_id)
        .first(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("automod_configs {guild_id}")))
}

/// Changes one of Discord's own settings.
async fn set(guild_id: &str, setting: &str, value: usize, reason: &str) -> Result<(), Failure> {
    let value = u8::try_from(value).ok();
    let mut changed = ServerSettings::default();
    match setting {
        "verificationLevel" => changed.verification_level = value,
        "explicitContentFilter" => changed.explicit_content_filter = value,
        _ => changed.default_message_notifications = value,
    }
    server_settings::edit(guild_id, &changed, reason).await?;
    Ok(())
}

async fn unmention(
    audited: &Audited,
    role_ids: &[String],
    reason: &str,
) -> Result<Result<String, String>, Failure> {
    let (server, report) = (&audited.read.server, &audited.report);
    let reach = BotReach::on(server.id()).await?;
    let settings = RoleSettings {
        mentionable: Some(false),
        ..RoleSettings::default()
    };
    let mut changed = 0;
    let mut out_of_reach: Vec<&str> = Vec::new();
    let roles = server.roles.iter();
    for role in roles.filter(|role| role.mentionable && role_ids.contains(&role.id)) {
        if role.managed || !reach.may_change(&role.id) {
            out_of_reach.push(&role.name);
            continue;
        }
        role_changes::edit(server.id(), &role.id, &settings, reason).await?;
        changed += 1;
    }
    let count = changed.to_string();
    let done = report.say_with("outcome_unmentioned", &[("count", &count)]);
    if out_of_reach.is_empty() {
        let nothing = || report.say("outcome_nothing_change");
        return Ok(Ok(if changed > 0 { done } else { nothing() }));
    }
    let done = if changed > 0 {
        format!("{done} ")
    } else {
        String::new()
    };
    let names = listed(out_of_reach, MOST_NAMES);
    let said = report.say_with(
        "outcome_unmention_blocked",
        &[("done", &done), ("names", &names)],
    );
    Ok(if changed > 0 { Ok(said) } else { Err(said) })
}

/// Takes from everybody the permissions that harm in the wrong hands.
async fn strip_everyone(
    audited: &Audited,
    reason: &str,
) -> Result<Result<String, String>, Failure> {
    let (server, report) = (&audited.read.server, &audited.report);
    let everyone = server.roles.iter().find(|role| server.is_everyone(role));
    let held = everyone.map_or(0, |role| role.permissions());
    let given: Vec<u128> = DANGEROUS
        .iter()
        .map(|(flag, ..)| *flag)
        .filter(|flag| held & flag != 0)
        .collect();
    if given.is_empty() {
        return Ok(Ok(report.say("outcome_nothing_remove")));
    }
    let settings = RoleSettings {
        permissions: Some(given.iter().fold(held, |kept, flag| kept & !flag)),
        ..RoleSettings::default()
    };
    // The role everybody has carries the identifier of the server.
    role_changes::edit(server.id(), server.id(), &settings, reason).await?;
    let count = given.len().to_string();
    Ok(Ok(report.say_with("outcome_removed", &[("count", &count)])))
}
