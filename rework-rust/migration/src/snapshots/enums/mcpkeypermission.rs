use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_type(
                sea_query::extension::postgres::Type::create()
                    .as_enum(Alias::new("McpKeyPermission"))
                    .values([Alias::new("READ_STATS"), Alias::new("READ_MEMBERS"), Alias::new("READ_SANCTIONS"), Alias::new("READ_STAFF"), Alias::new("READ_TICKETS"), Alias::new("READ_COMMUNITY"), Alias::new("READ_ECONOMY"), Alias::new("READ_MODERATION"), Alias::new("READ_ANALYTICS"), Alias::new("WRITE_SANCTIONS"), Alias::new("WRITE_MESSAGES"), Alias::new("WRITE_TICKETS"), Alias::new("WRITE_COMMUNITY"), Alias::new("WRITE_MEMBERS"), Alias::new("READ_WORKFLOWS"), Alias::new("WRITE_WORKFLOWS"), Alias::new("READ_SITE"), Alias::new("WRITE_SITE")])
                    .to_owned(),
            )
            .await?;
        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_type(
                sea_query::extension::postgres::Type::drop()
                    .name(Alias::new("McpKeyPermission"))
                    .to_owned(),
            )
            .await?;
        Ok(())
}
}
