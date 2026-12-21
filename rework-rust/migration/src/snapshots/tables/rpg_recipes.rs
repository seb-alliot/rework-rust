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
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("resultItemId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("ingredients")).json().not_null())
                    .col(ColumnDef::new(Alias::new("coinCost")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("levelRequired")).integer().not_null().default(1))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_recipes_resultItemId_fkey")
                    .from(Alias::new("rpg_recipes"), Alias::new("resultItemId"))
                    .to(Alias::new("rpg_items"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_recipes_guildId_fkey")
                    .from(Alias::new("rpg_recipes"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_recipes_guildId_idx")
                    .table(Alias::new("rpg_recipes"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_recipes_resultItemId")
                    .table(Alias::new("rpg_recipes"))
                    .col(Alias::new("resultItemId"))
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
                    .name("rpg_recipes_resultItemId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_recipes"))
                    .name("rpg_recipes_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_recipes_guildId_idx").table(Alias::new("rpg_recipes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_recipes_resultItemId").table(Alias::new("rpg_recipes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_recipes"))
                .to_owned())
            .await?;
        Ok(())
}
}
