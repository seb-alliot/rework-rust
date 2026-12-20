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
                    .table(Alias::new("rpg_recipes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("result_item_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("ingredients")).json().not_null())
                    .col(ColumnDef::new(Alias::new("coin_cost")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("level_required")).integer().not_null().default(1))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_recipes_result_item_id_rpg_items_fkey")
                    .from(Alias::new("rpg_recipes"), Alias::new("result_item_id"))
                    .to(Alias::new("rpg_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_recipes_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_recipes"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_recipes_guild_id")
                    .table(Alias::new("rpg_recipes"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_recipes_result_item_id")
                    .table(Alias::new("rpg_recipes"))
                    .col(Alias::new("result_item_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_recipes"))
                    .name("rpg_recipes_result_item_id_rpg_items_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_recipes"))
                    .name("rpg_recipes_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_recipes_guild_id").table(Alias::new("rpg_recipes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_recipes_result_item_id").table(Alias::new("rpg_recipes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_recipes"))
                .to_owned())
            .await?;
        Ok(())
}
}
