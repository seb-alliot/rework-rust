use sea_orm_migration::prelude::*;

/// The settings and the counters left by Code Police, the automatic translation and
/// Daily Algo. The bot's `20270329090000_remove_code_police_translation` deletes the same.
#[derive(DeriveMigrationName)]
pub struct Migration;

const FEATURES: [&str; 4] = ["codepolice", "code_police", "translation", "traduction"];

const COUNTERS: [&str; 3] = [
    "module_activation_stats",
    "module_usage_stats",
    "module_performance_stats",
];

const MODULES: [&str; 6] = [
    "codePolice",
    "codepolice",
    "translation",
    "dailyAlgo",
    "dailyalgo",
    "daily_algo",
];

fn rows_of<const N: usize>(table: &str, column: &str, names: [&str; N]) -> DeleteStatement {
    Query::delete()
        .from_table(Alias::new(table))
        .and_where(Expr::col(Alias::new(column)).is_in(names))
        .to_owned()
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .execute(rows_of("dashboard_feature_configs", "featureKey", FEATURES))
            .await?;
        for table in COUNTERS {
            manager
                .execute(rows_of(table, "moduleName", MODULES))
                .await?;
        }
        Ok(())
    }

    /// The rows are lost: nothing reads them any more.
    async fn down(&self, _manager: &SchemaManager) -> Result<(), DbErr> {
        Ok(())
    }
}
