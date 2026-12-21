// runique: column lengths recorded
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("ban_hygiene_records"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userTag")).string().null())
                    .col(ColumnDef::new(Alias::new("detectedDeletedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("notifiedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("unbannedAt")).date_time().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ban_hygiene_records_guildId_fkey")
                    .from(Alias::new("ban_hygiene_records"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ban_hygiene_records_guildId_userId_key")
                    .table(Alias::new("ban_hygiene_records"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ban_hygiene_records_guildId_unbannedAt_idx")
                    .table(Alias::new("ban_hygiene_records"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("unbannedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ban_hygiene_records"))
                    .name("ban_hygiene_records_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("ban_hygiene_records_guildId_userId_key").table(Alias::new("ban_hygiene_records")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("ban_hygiene_records_guildId_unbannedAt_idx").table(Alias::new("ban_hygiene_records")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ban_hygiene_records"))
                .to_owned())
            .await?;
        Ok(())
}
}
