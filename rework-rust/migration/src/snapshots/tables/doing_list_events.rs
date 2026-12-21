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
                    .table(Alias::new("doing_list_events"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("itemId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("actorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("actorName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("body")).string().null())
                    .col(ColumnDef::new(Alias::new("data")).json().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_events_itemId_fkey")
                    .from(Alias::new("doing_list_events"), Alias::new("itemId"))
                    .to(Alias::new("doing_list_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_events_itemId_createdAt_idx")
                    .table(Alias::new("doing_list_events"))
                    .col(Alias::new("itemId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_events"))
                    .name("doing_list_events_itemId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_events_itemId_createdAt_idx").table(Alias::new("doing_list_events")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("doing_list_events"))
                .to_owned())
            .await?;
        Ok(())
}
}
