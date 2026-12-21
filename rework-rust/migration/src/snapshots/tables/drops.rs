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
                    .table(Alias::new("drops"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("configId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("itemId")).string().null())
                    .col(ColumnDef::new(Alias::new("mode")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("amount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("jackpot")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("maxClaims")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("claimCount")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("expiresAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("closedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("deleteAfterMinutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("drops_guildId_fkey")
                    .from(Alias::new("drops"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("drops_configId_fkey")
                    .from(Alias::new("drops"), Alias::new("configId"))
                    .to(Alias::new("drop_configs"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drops_closedAt_expiresAt_idx")
                    .table(Alias::new("drops"))
                    .col(Alias::new("closedAt"))
                    .col(Alias::new("expiresAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drops_guildId_createdAt_idx")
                    .table(Alias::new("drops"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_drops_configId")
                    .table(Alias::new("drops"))
                    .col(Alias::new("configId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("drops"))
                    .name("drops_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("drops"))
                    .name("drops_configId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("drops_closedAt_expiresAt_idx").table(Alias::new("drops")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("drops_guildId_createdAt_idx").table(Alias::new("drops")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_drops_configId").table(Alias::new("drops")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("drops"))
                .to_owned())
            .await?;
        Ok(())
}
}
