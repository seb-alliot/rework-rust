//! The sections of a server's dashboard.
pub mod rights;
pub mod sections;

use std::collections::BTreeMap;

use runique::{
    prelude::*,
    sea_orm::{TransactionTrait, TryInsertResult},
};
use sea_query::OnConflict;

use super::modules::{
    self, MODULES, plan,
    states::{self, ServerModules, States},
};
use base_database::{db::now, server_part::ServerPart};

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

/// Changes the lines of the `sections`, each named once, and adds those the server
/// misses.
pub async fn change<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    sections: Vec<(&str, Changes)>,
) -> Result<(), DbErr> {
    // The lines that change the same columns are written together, always in the same
    // order: two saves at once can't block each other.
    let mut groups: BTreeMap<[bool; 3], Vec<feature::ActiveModel>> = BTreeMap::new();
    for (key, changes) in sections {
        let changed = [
            changes.enabled.is_some(),
            changes.channel_id.is_some(),
            changes.secondary_channel_id.is_some(),
        ];
        let name = modules::find(key).map_or(key, |module| module.name.as_str());
        groups
            .entry(changed)
            .or_default()
            .push(feature::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                guild_id: Set(guild_id.to_string()),
                feature_key: Set(key.to_string()),
                feature_name: Set(name.to_string()),
                enabled: Set(changes.enabled.unwrap_or(true)),
                channel_id: Set(changes.channel_id.flatten()),
                secondary_channel_id: Set(changes.secondary_channel_id.flatten()),
                updated_at: Set(now()),
                ..Default::default()
            });
    }
    groups.remove(&[false; 3]);

    for (changed, lines) in groups {
        let columns = [
            feature::Column::Enabled,
            feature::Column::ChannelId,
            feature::Column::SecondaryChannelId,
        ];
        let written = columns
            .into_iter()
            .zip(changed)
            .filter_map(|(column, is_changed)| is_changed.then_some(column))
            .chain([feature::Column::UpdatedAt]);
        feature::Entity::insert_many(lines)
            .on_conflict(
                OnConflict::columns([feature::Column::GuildId, feature::Column::FeatureKey])
                    .update_columns(written)
                    .to_owned(),
            )
            .exec_without_returning(db)
            .await?;
    }
    Ok(())
}

/// Turns the modules `switched` on or off in a single write, with the lines the
/// server misses. For a module named twice, the last state counts.
pub async fn switch<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    switched: &[(&str, bool)],
) -> Result<(), DbErr> {
    let states: HashMap<&str, bool> = switched.iter().copied().collect();
    if states.is_empty() {
        return Ok(());
    }
    let lines = states.into_iter().map(|(key, enabled)| {
        let name = modules::find(key).map_or(key, |module| module.name.as_str());
        feature::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_string()),
            feature_key: Set(key.to_string()),
            feature_name: Set(name.to_string()),
            enabled: Set(enabled),
            updated_at: Set(now()),
            ..Default::default()
        }
    });
    feature::Entity::insert_many(lines)
        .on_conflict(
            OnConflict::columns([feature::Column::GuildId, feature::Column::FeatureKey])
                .update_columns([feature::Column::Enabled, feature::Column::UpdatedAt])
                .to_owned(),
        )
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// The server's sections and the modules that run on it, with what its row says of
/// them. The lines the server misses are added; `None` for a server the database
/// doesn't know.
pub async fn of_server_named(
    db: &ADb,
    guild_id: &str,
) -> Result<Option<(ServerModules, Vec<Feature>, States)>, DbErr> {
    of_row(db, guild_id, ServerModules::of_server(db, guild_id)).await
}

/// The same for who needs more of the server's row: `row` reads it.
pub async fn of_row<Row: AsRef<ServerModules>>(
    db: &ADb,
    guild_id: &str,
    row: impl Future<Output = Result<Option<Row>, DbErr>>,
) -> Result<Option<(Row, Vec<Feature>, States)>, DbErr> {
    let (guild, features) = tokio::try_join!(row, stored(db, guild_id))?;
    let Some(guild) = guild else {
        return Ok(None);
    };
    let (features, running) = completed(db, guild.as_ref(), features).await?;
    Ok(Some((guild, features, running)))
}

/// `features` with the lines the server misses, and the modules that run.
async fn completed(
    db: &ADb,
    guild: &ServerModules,
    mut features: Vec<Feature>,
) -> Result<(Vec<Feature>, States), DbErr> {
    let lines: Vec<(&str, bool)> = features
        .iter()
        .map(|feature| (feature.key.as_str(), feature.enabled))
        .collect();
    let declared = states::declared(db, guild, &lines).await?;
    let running = states::running(&declared, plan::opened_plan(&guild.plan));
    complete(db, &guild.id, &mut features, &declared).await?;
    Ok((features, running))
}

/// The sections the server has a line for.
async fn stored(db: &ADb, guild_id: &str) -> Result<Vec<Feature>, DbErr> {
    let rows: Vec<(String, String, bool)> = search!(feature::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .columns([
            feature::Column::Id,
            feature::Column::FeatureKey,
            feature::Column::Enabled,
        ])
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
    let present: HashSet<&str> = features.iter().map(|line| line.key.as_str()).collect();
    let missing: Vec<feature::ActiveModel> = MODULES
        .iter()
        .map(|module| (module.key.as_str(), module.name.as_str()))
        .chain(OTHERS)
        .filter(|(key, _)| !present.contains(key))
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
