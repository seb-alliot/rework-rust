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
                    .table(Alias::new("drop_claims"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("dropId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("amount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("paidAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("attemptedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("attempts")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("abandonedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("drop_claims_dropId_fkey")
                    .from(Alias::new("drop_claims"), Alias::new("dropId"))
                    .to(Alias::new("drops"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drop_claims_dropId_userId_key")
                    .table(Alias::new("drop_claims"))
                    .col(Alias::new("dropId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drop_claims_guildId_createdAt_idx")
                    .table(Alias::new("drop_claims"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drop_claims_guildId_userId_createdAt_idx")
                    .table(Alias::new("drop_claims"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drop_claims_paidAt_abandonedAt_attemptedAt_idx")
                    .table(Alias::new("drop_claims"))
                    .col(Alias::new("paidAt"))
                    .col(Alias::new("abandonedAt"))
                    .col(Alias::new("attemptedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("drop_claims"))
                    .name("drop_claims_dropId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("drop_claims_dropId_userId_key").table(Alias::new("drop_claims")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("drop_claims_guildId_createdAt_idx").table(Alias::new("drop_claims")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("drop_claims_guildId_userId_createdAt_idx").table(Alias::new("drop_claims")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("drop_claims_paidAt_abandonedAt_attemptedAt_idx").table(Alias::new("drop_claims")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("drop_claims"))
                .to_owned())
            .await?;
        Ok(())
}
}
