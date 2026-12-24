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
                    .table(Alias::new("guild_network_members"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("networkId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("role")).string().not_null().default("MEMBER"))
                    .col(ColumnDef::new(Alias::new("addedById")).string().not_null())
                    .col(ColumnDef::new(Alias::new("addedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("localGroups")).array(ColumnType::Text).not_null().default("{}"))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("guild_network_members_networkId_fkey")
                    .from(Alias::new("guild_network_members"), Alias::new("networkId"))
                    .to(Alias::new("guild_networks"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("guild_network_members_guildId_fkey")
                    .from(Alias::new("guild_network_members"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_network_members_networkId_guildId_key")
                    .table(Alias::new("guild_network_members"))
                    .col(Alias::new("networkId"))
                    .col(Alias::new("guildId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_network_members_guildId_idx")
                    .table(Alias::new("guild_network_members"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("guild_network_members"))
                    .name("guild_network_members_networkId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("guild_network_members"))
                    .name("guild_network_members_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("guild_network_members_networkId_guildId_key").table(Alias::new("guild_network_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("guild_network_members_guildId_idx").table(Alias::new("guild_network_members")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("guild_network_members"))
                .to_owned())
            .await?;
        Ok(())
}
}
