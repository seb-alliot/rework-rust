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
                    .table(Alias::new("rpg_dungeons"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null().default("🏰"))
                    .col(ColumnDef::new(Alias::new("levelRequired")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("energyCost")).integer().not_null().default(40))
                    .col(ColumnDef::new(Alias::new("cooldownHours")).integer().not_null().default(24))
                    .col(ColumnDef::new(Alias::new("bossNames")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("completionCoins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("completionXp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("completionItemName")).string().null())
                    .col(ColumnDef::new(Alias::new("completionTitleId")).string().null())
                    .col(ColumnDef::new(Alias::new("completionRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("firstClearCoins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("firstClearXp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("firstClearItemName")).string().null())
                    .col(ColumnDef::new(Alias::new("firstClearTitleId")).string().null())
                    .col(ColumnDef::new(Alias::new("firstClearRoleId")).string().null())
                    .col(ColumnDef::new(Alias::new("firstClearUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("firstClearAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_dungeons_guildId_fkey")
                    .from(Alias::new("rpg_dungeons"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_dungeons_completionTitleId_fkey")
                    .from(Alias::new("rpg_dungeons"), Alias::new("completionTitleId"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_dungeons_firstClearTitleId_fkey")
                    .from(Alias::new("rpg_dungeons"), Alias::new("firstClearTitleId"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_dungeons_guildId_name_key")
                    .table(Alias::new("rpg_dungeons"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_dungeons_completionTitleId")
                    .table(Alias::new("rpg_dungeons"))
                    .col(Alias::new("completionTitleId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_dungeons_firstClearTitleId")
                    .table(Alias::new("rpg_dungeons"))
                    .col(Alias::new("firstClearTitleId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_dungeons"))
                    .name("rpg_dungeons_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_dungeons"))
                    .name("rpg_dungeons_completionTitleId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_dungeons"))
                    .name("rpg_dungeons_firstClearTitleId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_dungeons_guildId_name_key").table(Alias::new("rpg_dungeons")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_dungeons_completionTitleId").table(Alias::new("rpg_dungeons")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_dungeons_firstClearTitleId").table(Alias::new("rpg_dungeons")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_dungeons"))
                .to_owned())
            .await?;
        Ok(())
}
}
