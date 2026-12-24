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
                    .table(Alias::new("archipelago_discoveries"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("seaId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("islandId")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("archipelago_discoveries_seaId_fkey")
                    .from(Alias::new("archipelago_discoveries"), Alias::new("seaId"))
                    .to(Alias::new("archipelago_seas"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("archipelago_discoveries_seaId_islandId_key")
                    .table(Alias::new("archipelago_discoveries"))
                    .col(Alias::new("seaId"))
                    .col(Alias::new("islandId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("archipelago_discoveries_userId_idx")
                    .table(Alias::new("archipelago_discoveries"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("archipelago_discoveries"))
                    .name("archipelago_discoveries_seaId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("archipelago_discoveries_seaId_islandId_key").table(Alias::new("archipelago_discoveries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("archipelago_discoveries_userId_idx").table(Alias::new("archipelago_discoveries")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("archipelago_discoveries"))
                .to_owned())
            .await?;
        Ok(())
}
}
