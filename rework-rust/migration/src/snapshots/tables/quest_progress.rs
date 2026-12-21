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
                    .table(Alias::new("quest_progress"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("questId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("current")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("target")).integer().not_null())
                    .col(ColumnDef::new_with_type(Alias::new("status"), if manager.get_connection().get_database_backend() == sea_orm::DbBackend::Postgres { ColumnType::Enum { name: Alias::new("\"QuestProgressStatus\"").into_iden(), variants: vec![Alias::new("IN_PROGRESS").into_iden(), Alias::new("COMPLETED").into_iden(), Alias::new("CLAIMED").into_iden(), Alias::new("EXPIRED").into_iden()] } } else { ColumnType::String(Default::default()) }).not_null().default("IN_PROGRESS"))
                    .col(ColumnDef::new(Alias::new("claimedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("quest_progress_guildId_fkey")
                    .from(Alias::new("quest_progress"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("quest_progress_questId_fkey")
                    .from(Alias::new("quest_progress"), Alias::new("questId"))
                    .to(Alias::new("quest_definitions"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("quest_progress_guildId_userId_questId_dateKey_key")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("questId"))
                    .col(Alias::new("dateKey"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("quest_progress_guildId_userId_status_idx")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("quest_progress_guildId_dateKey_idx")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("dateKey"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("quest_progress_userId_status_idx")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_quest_progress_questId")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("questId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("quest_progress"))
                    .name("quest_progress_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("quest_progress"))
                    .name("quest_progress_questId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("quest_progress_guildId_userId_questId_dateKey_key").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("quest_progress_guildId_userId_status_idx").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("quest_progress_guildId_dateKey_idx").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("quest_progress_userId_status_idx").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_quest_progress_questId").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("quest_progress"))
                .to_owned())
            .await?;
        Ok(())
}
}
