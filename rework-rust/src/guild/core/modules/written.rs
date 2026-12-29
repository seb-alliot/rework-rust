//! Where the state of a module is written: its line among the sections, the older
//! columns of the server, and the table some modules keep their own switch in.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use super::find;
use crate::{features, network::data_server, save};
use base_database::db::{create_or_change, now};
use entities_measures::module_activation_stat as activation;
use entities_progression::{level_config, ranked_config, starboard_config};
use entities_sanctions::ban_appeal_config;
use entities_servers::guild;

/// The modules whose activation is counted, and the name they are counted under.
const COUNTED: [(&str, &str); 9] = [
    ("codepolice", "codePolice"),
    ("translation", "translation"),
    ("sanctions", "sanction"),
    ("nickname_moderation", "nicknameModeration"),
    ("auto_thread", "autoThread"),
    ("fun", "fun"),
    ("leveling", "leveling"),
    ("tickets", "ticket"),
    ("analytics", "analytics"),
];

/// Writes the modules `states` on or off, all or none.
pub(super) async fn write(db: &ADb, guild_id: &str, states: &[(&str, bool)]) -> Result<(), DbErr> {
    let data_id = data_server(db, guild_id).await;
    let transaction = db.begin().await?;
    save(&transaction, guild_id, older_columns(states)).await?;
    for (key, enabled) in states {
        own_table(&transaction, guild_id, &data_id, key, *enabled).await?;
    }
    features::switch(&transaction, guild_id, states).await?;
    transaction.commit().await
}

/// The columns of the server that held these states before the sections did: the bot
/// still reads some.
fn older_columns(states: &[(&str, bool)]) -> guild::ActiveModel {
    let mut row = <guild::ActiveModel as Default>::default();
    for (key, enabled) in states {
        let on = Set(*enabled);
        let field = find(key).and_then(|module| module.legacy_field.as_deref());
        match field.unwrap_or_default() {
            "analyticsEnabled" => row.analytics_enabled = on,
            "autoNicknameModerationEnabled" => row.auto_nickname_moderation_enabled = on,
            "autoThreadEnabled" => row.auto_thread_enabled = on,
            "clansEnabled" => row.clans_enabled = on,
            "codePoliceEnabled" => row.code_police_enabled = on,
            "confessionEnabled" => row.confession_enabled = on,
            "digestEnabled" => row.digest_enabled = on,
            "dropsEnabled" => row.drops_enabled = on,
            "economyEnabled" => row.economy_enabled = on,
            "funEnabled" => row.fun_enabled = on,
            "sanctionReportEnabled" => {
                row.sanction_report_enabled = Set(*enabled);
                row.sanction_sync_enabled = on;
            }
            "translationEnabled" => row.translation_enabled = on,
            "verificationEnabled" => row.verification_enabled = on,
            "youtubeEnabled" => row.youtube_enabled = on,
            _ => {}
        }
    }
    row
}

/// The switch of the modules the bot reads in a table of their own.
async fn own_table(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    data_id: &str,
    key: &str,
    enabled: bool,
) -> Result<(), DbErr> {
    let (guild_id, enabled) = (Set(guild_id.to_string()), Set(enabled));
    match key {
        "leveling" => {
            let row = level_config::ActiveModel {
                guild_id,
                enabled,
                ..Default::default()
            };
            create_or_change(transaction, row, &[level_config::Column::GuildId]).await?;
        }
        "prestige" => {
            // Shared by a network, as the bot reads it.
            let row = ranked_config::ActiveModel {
                guild_id: Set(data_id.to_string()),
                enabled,
                ..Default::default()
            };
            create_or_change(transaction, row, &[ranked_config::Column::GuildId]).await?;
        }
        "starboard" => {
            let row = starboard_config::ActiveModel {
                guild_id,
                enabled,
                ..Default::default()
            };
            create_or_change(transaction, row, &[starboard_config::Column::GuildId]).await?;
        }
        "ban_appeals" => {
            let row = ban_appeal_config::ActiveModel {
                guild_id,
                enabled,
                ..Default::default()
            };
            create_or_change(transaction, row, &[ban_appeal_config::Column::GuildId]).await?;
        }
        _ => {}
    }
    Ok(())
}

/// Notes since when the modules `states` are on or off. A count that fails doesn't
/// undo the switch.
pub(super) async fn count(db: &ADb, guild_id: &str, states: &[(&str, bool)]) {
    if let Err(error) = try_count(db, guild_id, states).await {
        tracing::warn!(%error, guild_id, "suivi d'activation des modules non écrit");
    }
}

async fn try_count(db: &ADb, guild_id: &str, states: &[(&str, bool)]) -> Result<(), DbErr> {
    let counted: Vec<(&str, &str, bool)> = states
        .iter()
        .filter_map(|(key, enabled)| {
            let (_, name) = COUNTED.iter().find(|(counted, _)| counted == key)?;
            Some((*key, *name, *enabled))
        })
        .collect();
    if counted.is_empty() {
        return Ok(());
    }
    let since: HashMap<String, Option<NaiveDateTime>> =
        search!(activation::Entity => GuildId eq guild_id)
            .all(db)
            .await?
            .into_iter()
            .map(|line| (line.module_name, line.activated_at))
            .collect();
    for (key, name, enabled) in counted {
        let mut row = activation::ActiveModel {
            guild_id: Set(Some(guild_id.to_string())),
            module_name: Set(name.to_string()),
            enabled: Set(enabled),
            config: Set(Some(json!({ "featureKey": key }))),
            deactivated_at: Set((!enabled).then(now)),
            ..Default::default()
        };
        if enabled {
            let first = since.get(name).copied().flatten();
            row.activated_at = Set(Some(first.unwrap_or_else(now)));
        }
        let key = [activation::Column::GuildId, activation::Column::ModuleName];
        create_or_change(db, row, &key).await?;
    }
    Ok(())
}
