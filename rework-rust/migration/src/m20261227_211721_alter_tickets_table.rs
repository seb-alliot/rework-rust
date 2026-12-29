// runique: from m20261224_004349_alter_tickets_table
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name("tickets_guildId_requesterEmail_idx")
                    .table(Alias::new("tickets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("requesterEmail"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_index(
            manager,
            "tickets",
            "tickets_guildId_requesterEmail_idx",
        )
        .await?;
        Ok(())
    }
}
