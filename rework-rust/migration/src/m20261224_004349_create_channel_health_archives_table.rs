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
                    .table(Alias::new("channel_health_archives"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("channelName"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("previousParentId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("previousPosition"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("permissionOverwrites"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("archivedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("restoredAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("restoredBy")).string().null())
                    .primary_key(
                        Index::create()
                            .col(Alias::new("guildId"))
                            .col(Alias::new("channelId")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("channel_health_archives_guildId_fkey")
                            .from(Alias::new("channel_health_archives"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_health_archives_guildId_restoredAt_idx")
                    .table(Alias::new("channel_health_archives"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("restoredAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("channel_health_archives"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
