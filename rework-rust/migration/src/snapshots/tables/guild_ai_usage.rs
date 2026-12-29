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
                    .table(Alias::new("guild_ai_usage"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("keyRef")).string().not_null())
                    .col(ColumnDef::new(Alias::new("monthKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("count")).integer().not_null().default(0))
                    .primary_key(Index::create().col(Alias::new("guildId")).col(Alias::new("keyRef")).col(Alias::new("monthKey")))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("guild_ai_usage_guildId_fkey")
                    .from(Alias::new("guild_ai_usage"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("guild_ai_usage"))
                    .name("guild_ai_usage_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("guild_ai_usage"))
                .to_owned())
            .await?;
        Ok(())
}
}
