//! The sections of a server's dashboard.
pub mod rights;
pub mod sections;

use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{TransactionTrait, TryInsertResult};
use sea_query::OnConflict;

use super::modules::{
    self, MODULES, plan,
    states::{self, States},
};
use base::common::database::db::now;
use entities_servers::guild;
use entities_settings::{dashboard_feature_config as feature, dashboard_role_access as level_rule};

/// Sections that aren't modules.
const OTHERS: [(&str, &str); 2] = [
    ("mcp_integrations", "Intégrations (clés MCP)"),
    ("content", "Contenu"),
];

pub struct Feature {
    pub id: String,
    pub key: String,
    pub enabled: bool,
}

/// What a write changes in a section.
#[derive(Default)]
pub struct Changes {
    pub enabled: Option<bool>,
    pub channel_id: Option<Option<String>>,
    pub secondary_channel_id: Option<Option<String>>,
}

/// Changes the line of the section `key`, added when the server misses it.
pub async fn change<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    key: &str,
    changes: Changes,
) -> Result<(), DbErr> {
    let mut columns = Vec::new();
    for (is_changed, column) in [
        (changes.enabled.is_some(), feature::Column::Enabled),
        (changes.channel_id.is_some(), feature::Column::ChannelId),
        (
            changes.secondary_channel_id.is_some(),
            feature::Column::SecondaryChannelId,
        ),
    ] {
        if is_changed {
            columns.push(column);
        }
    }
    if columns.is_empty() {
        return Ok(());
    }
    columns.push(feature::Column::UpdatedAt);

    let name = modules::find(key).map_or(key, |module| module.name.as_str());
    feature::Entity::insert(feature::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(guild_id.to_string()),
        feature_key: Set(key.to_string()),
        feature_name: Set(name.to_string()),
        enabled: Set(changes.enabled.unwrap_or(true)),
        channel_id: Set(changes.channel_id.flatten()),
        secondary_channel_id: Set(changes.secondary_channel_id.flatten()),
        updated_at: Set(now()),
        ..Default::default()
    })
    .on_conflict(
        OnConflict::columns([feature::Column::GuildId, feature::Column::FeatureKey])
            .update_columns(columns)
            .to_owned(),
    )
    .exec_without_returning(db)
    .await?;
    Ok(())
}

/// The server's sections, and the modules that run on it. The lines the server
/// misses are added.
pub async fn of_server(db: &ADb, guild: &guild::Model) -> Result<(Vec<Feature>, States), DbErr> {
    let mut features = stored(db, &guild.id).await?;
    let lines: Vec<(&str, bool)> = features
        .iter()
        .map(|feature| (feature.key.as_str(), feature.enabled))
        .collect();
    let declared = states::declared(db, guild, &lines).await?;
    let running = states::running(&declared, plan::plan_of(guild));
    complete(db, &guild.id, &mut features, &declared).await?;
    Ok((features, running))
}

/// The sections the server has a line for.
async fn stored(db: &ADb, guild_id: &str) -> Result<Vec<Feature>, DbErr> {
    let rows: Vec<(String, String, bool)> = feature::Entity::find()
        .select_only()
        .columns([
            feature::Column::Id,
            feature::Column::FeatureKey,
            feature::Column::Enabled,
        ])
        .filter(feature::Column::GuildId.eq(guild_id))
        .into_tuple()
        .all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(id, key, enabled)| Feature { id, key, enabled })
        .collect())
}

/// Adds the lines the server misses to `features`, each with the rights of the
/// staff levels. A line decides whether its module runs: it takes the state
/// the server had `declared` for it.
async fn complete(
    db: &ADb,
    guild_id: &str,
    features: &mut Vec<Feature>,
    declared: &States,
) -> Result<(), DbErr> {
    let missing: Vec<feature::ActiveModel> = MODULES
        .iter()
        .map(|module| (module.key.as_str(), module.name.as_str()))
        .chain(OTHERS)
        .filter(|(key, _)| !features.iter().any(|feature| feature.key == *key))
        .map(|(key, name)| feature::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_string()),
            feature_key: Set(key.to_string()),
            feature_name: Set(name.to_string()),
            enabled: Set(declared.get(key).copied().unwrap_or(true)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .collect();
    if missing.is_empty() {
        return Ok(());
    }

    let transaction = db.begin().await?;
    // Another request may add the same lines: only those added here get rights.
    let added = feature::Entity::insert_many(missing)
        .on_conflict_do_nothing_on([feature::Column::GuildId, feature::Column::FeatureKey])
        .exec_with_returning_many(&transaction)
        .await?;
    if let TryInsertResult::Inserted(added) = added {
        let rights = added.iter().flat_map(|feature| {
            (0..=2).map(move |level| level_rule::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(guild_id.to_string()),
                feature_id: Set(feature.id.clone()),
                staff_role_level: Set(level),
                can_view: Set(true),
                can_moderate: Set(level >= 1),
                can_configure: Set(level >= 2),
                can_delete: Set(level >= 2),
                updated_at: Set(now()),
                ..Default::default()
            })
        });
        level_rule::Entity::insert_many(rights)
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await?;

    *features = stored(db, guild_id).await?;
    Ok(())
}
