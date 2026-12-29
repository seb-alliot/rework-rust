// runique: from m20261221_172249_create_member_profiles_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("member_profiles_guildId_guildLeftAt_idx")
                    .table(Alias::new("member_profiles"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("guildLeftAt"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "member_profiles",
            "member_profiles_guildId_guildLeftAt_idx",
        )
        .await?;
        Ok(())
    }
}
