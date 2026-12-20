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
                    .table(Alias::new("rpg_inventory_items"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("rpg_profile_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("item_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("quantity")).integer().not_null().default(1))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_inventory_items_rpg_profile_id_rpg_profiles_fkey")
                    .from(Alias::new("rpg_inventory_items"), Alias::new("rpg_profile_id"))
                    .to(Alias::new("rpg_profiles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_inventory_items_item_id_rpg_items_fkey")
                    .from(Alias::new("rpg_inventory_items"), Alias::new("item_id"))
                    .to(Alias::new("rpg_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_inventory_items_rpg_profile_id_item_id_uniq")
                    .table(Alias::new("rpg_inventory_items"))
                    .col(Alias::new("rpg_profile_id"))
                    .col(Alias::new("item_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_inventory_items_item_id")
                    .table(Alias::new("rpg_inventory_items"))
                    .col(Alias::new("item_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_inventory_items"))
                    .name("rpg_inventory_items_rpg_profile_id_rpg_profiles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_inventory_items"))
                    .name("rpg_inventory_items_item_id_rpg_items_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_inventory_items_rpg_profile_id_item_id_uniq").table(Alias::new("rpg_inventory_items")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_inventory_items_item_id").table(Alias::new("rpg_inventory_items")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_inventory_items"))
                .to_owned())
            .await?;
        Ok(())
}
}
