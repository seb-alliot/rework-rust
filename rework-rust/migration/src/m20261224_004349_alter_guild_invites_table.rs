// runique: from m20261221_172249_create_guild_invites_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guild_invites"))
                    .add_column(
                        ColumnDef::new(Alias::new("joinRoleIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guild_invites"))
                    .add_column(
                        ColumnDef::new(Alias::new("allowedUserIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_invites_guildId_createdAt_idx")
                    .table(Alias::new("guild_invites"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "guild_invites",
            "guild_invites_guildId_createdAt_idx",
        )
        .await?;

        runique_cli::migration::runtime::drop_column(manager, "guild_invites", "allowedUserIds")
            .await?;

        runique_cli::migration::runtime::drop_column(manager, "guild_invites", "joinRoleIds")
            .await?;
        Ok(())
    }
}
