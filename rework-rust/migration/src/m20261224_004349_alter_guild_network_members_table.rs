// runique: from m20261221_172249_create_guild_network_members_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .alter_table(
                Table::alter()
                    .table(Alias::new("guild_network_members"))
                    .add_column(
                        ColumnDef::new(Alias::new("localGroups"))
                            .array(ColumnType::Text)
                            .not_null()
                            .default("{}"),
                    )
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_column(
            manager,
            "guild_network_members",
            "localGroups",
        )
        .await?;
        Ok(())
    }
}
