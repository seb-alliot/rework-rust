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
                    .table(Alias::new("doing_list_item_links"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("fromId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("toId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdById")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_item_links_fromId_fkey")
                    .from(Alias::new("doing_list_item_links"), Alias::new("fromId"))
                    .to(Alias::new("doing_list_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_item_links_toId_fkey")
                    .from(Alias::new("doing_list_item_links"), Alias::new("toId"))
                    .to(Alias::new("doing_list_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_item_links_fromId_toId_type_key")
                    .table(Alias::new("doing_list_item_links"))
                    .col(Alias::new("fromId"))
                    .col(Alias::new("toId"))
                    .col(Alias::new("type"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_item_links_toId_idx")
                    .table(Alias::new("doing_list_item_links"))
                    .col(Alias::new("toId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_item_links"))
                    .name("doing_list_item_links_fromId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_item_links"))
                    .name("doing_list_item_links_toId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_item_links_fromId_toId_type_key").table(Alias::new("doing_list_item_links")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_item_links_toId_idx").table(Alias::new("doing_list_item_links")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("doing_list_item_links"))
                .to_owned())
            .await?;
        Ok(())
}
}
