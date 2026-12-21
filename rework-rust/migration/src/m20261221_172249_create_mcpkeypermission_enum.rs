// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::create_enum_type(
            manager,
            "\"McpKeyPermission\"",
            &[
                "READ_STATS",
                "READ_MEMBERS",
                "READ_SANCTIONS",
                "READ_STAFF",
                "READ_TICKETS",
                "READ_COMMUNITY",
                "READ_ECONOMY",
                "READ_MODERATION",
                "READ_ANALYTICS",
                "WRITE_SANCTIONS",
                "WRITE_MESSAGES",
                "WRITE_TICKETS",
                "WRITE_COMMUNITY",
                "WRITE_MEMBERS",
                "READ_WORKFLOWS",
                "WRITE_WORKFLOWS",
                "READ_SITE",
                "WRITE_SITE",
            ],
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        runique_cli::migration::runtime::drop_enum_type(manager, "\"McpKeyPermission\"").await?;
        Ok(())
    }
}
