//! Which modules run on a server.
use runique::{prelude::*, utils::aliases::ADb};

use super::{MODULES, Module, requirements};
use crate::network::data_server;
use base::common::database::db::read_column;
use entities_progression::{level_config, ranked_config};
use entities_sanctions::ban_appeal_config;
use entities_servers::guild;

/// Which modules run, by their key.
pub type States = HashMap<&'static str, bool>;

/// What the server chose for each module: its line in `dashboard_features`
/// (`stored`), else the module's own table, else the older column of `guilds`,
/// else the registry's default.
pub async fn declared(
    db: &ADb,
    guild: &guild::Model,
    stored: &[(&str, bool)],
) -> Result<States, DbErr> {
    let id = guild.id.as_str();
    let data_id = data_server(db, id).await;
    let (leveling, prestige, appeals) = tokio::try_join!(
        read_column::<level_config::Entity, bool>(
            db,
            level_config::Column::Enabled,
            (level_config::Column::GuildId, id),
        ),
        read_column::<ranked_config::Entity, bool>(
            db,
            ranked_config::Column::Enabled,
            (ranked_config::Column::GuildId, &data_id),
        ),
        read_column::<ban_appeal_config::Entity, bool>(
            db,
            ban_appeal_config::Column::Enabled,
            (ban_appeal_config::Column::GuildId, id),
        ),
    )?;

    let line = |module: &Module| {
        let of = |key: &str| {
            stored
                .iter()
                .find(|(stored, _)| *stored == key)
                .map(|(_, enabled)| *enabled)
        };
        of(&module.key).or_else(|| module.aliases.iter().find_map(|alias| of(alias)))
    };
    let own_table = |module: &Module| match module.key.as_str() {
        "leveling" => leveling,
        "prestige" => prestige,
        "ban_appeals" => appeals,
        _ => None,
    };
    Ok(MODULES
        .iter()
        .map(|module| {
            let enabled = module.core
                || line(module)
                    .or_else(|| own_table(module))
                    .or_else(|| legacy(guild, module.legacy_field.as_deref()?))
                    .unwrap_or(module.default_enabled);
            (module.key.as_str(), enabled)
        })
        .collect())
}

/// What really runs: the plan closes some of the modules `declared`, and a
/// module stops with those it needs.
pub fn running(declared: &States, plan: &str) -> States {
    let opened = |module: &Module| {
        module.core
            || declared.get(module.key.as_str()) == Some(&true)
                && module.is_in(plan)
                && !module.paused
    };
    MODULES
        .iter()
        .map(|module| {
            let enabled = opened(module) && requirements(module).into_iter().all(opened);
            (module.key.as_str(), enabled)
        })
        .collect()
}

fn legacy(guild: &guild::Model, field: &str) -> Option<bool> {
    Some(match field {
        "analyticsEnabled" => guild.analytics_enabled,
        "autoNicknameModerationEnabled" => guild.auto_nickname_moderation_enabled,
        "autoThreadEnabled" => guild.auto_thread_enabled,
        "clansEnabled" => guild.clans_enabled,
        "codePoliceEnabled" => guild.code_police_enabled,
        "digestEnabled" => guild.digest_enabled,
        "dropsEnabled" => guild.drops_enabled,
        "economyEnabled" => guild.economy_enabled,
        "funEnabled" => guild.fun_enabled,
        "sanctionReportEnabled" => guild.sanction_report_enabled,
        "translationEnabled" => guild.translation_enabled,
        "verificationEnabled" => guild.verification_enabled,
        "youtubeEnabled" => guild.youtube_enabled,
        _ => return None,
    })
}
