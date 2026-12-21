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
                    .table(Alias::new("module_activation_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("moduleName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("config")).json().null())
                    .col(ColumnDef::new(Alias::new("activatedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("deactivatedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("lastUsedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("module_activation_stats_guildId_fkey")
                    .from(Alias::new("module_activation_stats"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("module_activation_stats_guildId_moduleName_key")
                    .table(Alias::new("module_activation_stats"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("moduleName"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("module_activation_stats_guildId_enabled_idx")
                    .table(Alias::new("module_activation_stats"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("module_activation_stats_moduleName_enabled_idx")
                    .table(Alias::new("module_activation_stats"))
                    .col(Alias::new("moduleName"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("module_activation_stats"))
                    .name("module_activation_stats_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("module_activation_stats_guildId_moduleName_key").table(Alias::new("module_activation_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("module_activation_stats_guildId_enabled_idx").table(Alias::new("module_activation_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("module_activation_stats_moduleName_enabled_idx").table(Alias::new("module_activation_stats")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("module_activation_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
