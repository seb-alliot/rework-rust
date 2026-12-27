//! The tables giving the sanction of each repetition.
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{TransactionTrait, TryInsertResult};

use base_database::db::now;
use entities_sanctions::{
    sanction_table,
    sanction_tier::{self, SanctionType as Action},
};

/// A sanction, its length in seconds when it has one, and its reason.
type DefaultTier = (Action, Option<i32>, &'static str);

/// What a server starts with: for each offence, a sanction per repetition, its
/// length in seconds when it has one.
static DEFAULT_TABLES: [(&str, [DefaultTier; 5]); 2] = [
    (
        "Spam",
        [
            (Action::Warn, None, "Avertissement automatique pour Spam"),
            (Action::Timeout, Some(3600), "Spam excessif (Timeout 1h)"),
            (
                Action::Timeout,
                Some(86_400),
                "Récidive de Spam (Timeout 24h)",
            ),
            (Action::Kick, None, "Spam persistant après avertissements"),
            (Action::Ban, None, "Bannissement pour Spam"),
        ],
    ),
    (
        "Insultes",
        [
            (
                Action::Warn,
                None,
                "Avertissement pour langage inapproprié / insultes",
            ),
            (
                Action::Timeout,
                Some(43_200),
                "Insultes / langage agressif (Timeout 12h)",
            ),
            (
                Action::Timeout,
                Some(259_200),
                "Récidive d'insultes (Timeout 3 jours)",
            ),
            (Action::Kick, None, "Comportement toxique répété"),
            (
                Action::Ban,
                None,
                "Bannissement définitif pour toxicité extrême",
            ),
        ],
    ),
];

#[derive(Serialize)]
pub struct ShownTable {
    pub id: String,
    pub name: String,
    pub tiers: Vec<ShownTier>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTier {
    pub id: String,
    pub level: i32,
    pub action: Action,
    pub duration_seconds: Option<i32>,
    pub weight: i32,
    pub custom_reason: Option<String>,
}

/// The tables giving the sanction of each repetition. A server without any gets
/// the default ones.
pub async fn all_tables(db: &ADb, guild_id: &str) -> Result<Vec<ShownTable>, DbErr> {
    let mut tables = tables_of(db, guild_id).await?;
    if tables.is_empty() {
        add_default_tables(db, guild_id).await?;
        tables = tables_of(db, guild_id).await?;
    }
    let ids: Vec<&str> = tables.iter().map(|table| table.id.as_str()).collect();
    let tiers = search!(sanction_tier::Entity => TableId in (ids), asc Level)
        .all(db)
        .await?;
    let mut tiers_of: HashMap<String, Vec<ShownTier>> = HashMap::new();
    for tier in tiers {
        tiers_of.entry(tier.table_id).or_default().push(ShownTier {
            id: tier.id,
            level: tier.level,
            action: tier.action,
            duration_seconds: tier.duration_seconds,
            weight: tier.weight,
            custom_reason: tier.custom_reason,
        });
    }
    Ok(tables
        .into_iter()
        .map(|table| ShownTable {
            tiers: tiers_of.remove(&table.id).unwrap_or_default(),
            id: table.id,
            name: table.name,
        })
        .collect())
}

async fn tables_of(db: &ADb, guild_id: &str) -> Result<Vec<sanction_table::Model>, DbErr> {
    search!(sanction_table::Entity => GuildId eq guild_id, asc CreatedAt)
        .all(db)
        .await
}

async fn add_default_tables(db: &ADb, guild_id: &str) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let tables = DEFAULT_TABLES
        .iter()
        .map(|(name, _)| sanction_table::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_string()),
            name: Set((*name).to_string()),
            updated_at: Set(now()),
            ..Default::default()
        });
    // Another request may add the same ones: only those added here get tiers.
    let added = sanction_table::Entity::insert_many(tables)
        .on_conflict_do_nothing_on([
            sanction_table::Column::GuildId,
            sanction_table::Column::Name,
        ])
        .exec_with_returning_many(&transaction)
        .await?;
    if let TryInsertResult::Inserted(added) = added {
        let tiers = added.iter().flat_map(|table| {
            DEFAULT_TABLES
                .iter()
                .filter(move |(name, _)| *name == table.name)
                .flat_map(|(_, tiers)| (1..).zip(tiers))
                .map(
                    move |(level, (action, seconds, reason))| sanction_tier::ActiveModel {
                        id: Set(Uuid::now_v7().to_string()),
                        table_id: Set(table.id.clone()),
                        level: Set(level),
                        action: Set(action.clone()),
                        duration_seconds: Set(*seconds),
                        custom_reason: Set(Some((*reason).to_string())),
                        updated_at: Set(now()),
                        ..Default::default()
                    },
                )
        });
        sanction_tier::Entity::insert_many(tiers)
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await
}
