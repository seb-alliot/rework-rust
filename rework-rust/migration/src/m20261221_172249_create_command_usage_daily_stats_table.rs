// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("command_usage_daily_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("commandName"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("uses"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("errors"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("totalMs"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .primary_key(
                        Index::create()
                            .col(Alias::new("guildId"))
                            .col(Alias::new("dateKey"))
                            .col(Alias::new("commandName"))
                            .col(Alias::new("userId")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("command_usage_daily_stats_guildId_fkey")
                            .from(
                                Alias::new("command_usage_daily_stats"),
                                Alias::new("guildId"),
                            )
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("command_usage_daily_stats"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
