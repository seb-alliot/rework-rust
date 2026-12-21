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
                    .table(Alias::new("level_role_rewards"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("roleId")).string().not_null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("level_role_rewards_guildId_fkey")
                    .from(Alias::new("level_role_rewards"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("level_role_rewards_guildId_level_key")
                    .table(Alias::new("level_role_rewards"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("level"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("level_role_rewards"))
                    .name("level_role_rewards_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("level_role_rewards_guildId_level_key").table(Alias::new("level_role_rewards")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("level_role_rewards"))
                .to_owned())
            .await?;
        Ok(())
}
}
