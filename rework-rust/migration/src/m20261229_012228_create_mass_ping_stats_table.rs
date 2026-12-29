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
                    .table(Alias::new("mass_ping_stats"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sentAt")).date_time().not_null())
                    .col(
                        ColumnDef::new(Alias::new("messagesBefore"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("messagesAfter"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("activeBefore")).integer().null())
                    .col(
                        ColumnDef::new(Alias::new("activeAfter"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("leavesBefore")).integer().null())
                    .col(
                        ColumnDef::new(Alias::new("leavesAfter"))
                            .integer()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("mass_ping_stats_guildId_fkey")
                            .from(Alias::new("mass_ping_stats"), Alias::new("guildId"))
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
                    .name("mass_ping_stats_guildId_sentAt_idx")
                    .table(Alias::new("mass_ping_stats"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("sentAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("mass_ping_stats"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
