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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("from_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("to_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("kind")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_by_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_item_links_from_id_doing_list_items_fkey")
                    .from(Alias::new("doing_list_item_links"), Alias::new("from_id"))
                    .to(Alias::new("doing_list_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("doing_list_item_links_to_id_doing_list_items_fkey")
                    .from(Alias::new("doing_list_item_links"), Alias::new("to_id"))
                    .to(Alias::new("doing_list_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("doing_list_item_links_from_id_to_id_kind_uniq")
                    .table(Alias::new("doing_list_item_links"))
                    .col(Alias::new("from_id"))
                    .col(Alias::new("to_id"))
                    .col(Alias::new("kind"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_doing_list_item_links_to_id")
                    .table(Alias::new("doing_list_item_links"))
                    .col(Alias::new("to_id"))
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
                    .name("doing_list_item_links_from_id_doing_list_items_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("doing_list_item_links"))
                    .name("doing_list_item_links_to_id_doing_list_items_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("doing_list_item_links_from_id_to_id_kind_uniq").table(Alias::new("doing_list_item_links")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_doing_list_item_links_to_id").table(Alias::new("doing_list_item_links")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("doing_list_item_links"))
                .to_owned())
            .await?;
        Ok(())
}
}
