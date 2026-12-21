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
                    .table(Alias::new("rpg_quest_progress"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("questId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("windowKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("teamKey")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("current")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("target")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("IN_PROGRESS"))
                    .col(ColumnDef::new(Alias::new("completions")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("completedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("claimedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_quest_progress_guildId_fkey")
                    .from(Alias::new("rpg_quest_progress"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_quest_progress_questId_fkey")
                    .from(Alias::new("rpg_quest_progress"), Alias::new("questId"))
                    .to(Alias::new("rpg_quests"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_quest_progress_questId_userId_windowKey_teamKey_key")
                    .table(Alias::new("rpg_quest_progress"))
                    .col(Alias::new("questId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("windowKey"))
                    .col(Alias::new("teamKey"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_quest_progress_guildId_userId_windowKey_idx")
                    .table(Alias::new("rpg_quest_progress"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("windowKey"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_quest_progress_questId_windowKey_teamKey_idx")
                    .table(Alias::new("rpg_quest_progress"))
                    .col(Alias::new("questId"))
                    .col(Alias::new("windowKey"))
                    .col(Alias::new("teamKey"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_quest_progress_questId_userId_claimedAt_idx")
                    .table(Alias::new("rpg_quest_progress"))
                    .col(Alias::new("questId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("claimedAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_quest_progress"))
                    .name("rpg_quest_progress_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_quest_progress"))
                    .name("rpg_quest_progress_questId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_quest_progress_questId_userId_windowKey_teamKey_key").table(Alias::new("rpg_quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_quest_progress_guildId_userId_windowKey_idx").table(Alias::new("rpg_quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_quest_progress_questId_windowKey_teamKey_idx").table(Alias::new("rpg_quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_quest_progress_questId_userId_claimedAt_idx").table(Alias::new("rpg_quest_progress")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_quest_progress"))
                .to_owned())
            .await?;
        Ok(())
}
}
