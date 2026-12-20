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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("quest_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("current")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("target")).integer().not_null())
                    .col(ColumnDef::new_with_type(Alias::new("status"), if manager.get_connection().get_database_backend() == sea_orm::DbBackend::Postgres { ColumnType::Enum { name: Alias::new("QuestProgressStatus").into_iden(), variants: vec![Alias::new("IN_PROGRESS").into_iden(), Alias::new("COMPLETED").into_iden(), Alias::new("CLAIMED").into_iden(), Alias::new("EXPIRED").into_iden()] } } else { ColumnType::String(Default::default()) }).not_null().default("IN_PROGRESS"))
                    .col(ColumnDef::new(Alias::new("claimed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("quest_progress_guild_id_guilds_fkey")
                    .from(Alias::new("quest_progress"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("quest_progress_quest_id_quest_definitions_fkey")
                    .from(Alias::new("quest_progress"), Alias::new("quest_id"))
                    .to(Alias::new("quest_definitions"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("quest_progress_guild_id_user_id_quest_id_date_key_uniq")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("quest_id"))
                    .col(Alias::new("date_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_quest_progress_guild_id_user_id_status")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_quest_progress_guild_id_date_key")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("date_key"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_quest_progress_user_id_status")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_quest_progress_quest_id")
                    .table(Alias::new("quest_progress"))
                    .col(Alias::new("quest_id"))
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
                    .name("quest_progress_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("quest_progress"))
                    .name("quest_progress_quest_id_quest_definitions_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("quest_progress_guild_id_user_id_quest_id_date_key_uniq").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_quest_progress_guild_id_user_id_status").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_quest_progress_guild_id_date_key").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_quest_progress_user_id_status").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_quest_progress_quest_id").table(Alias::new("quest_progress")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("quest_progress"))
                .to_owned())
            .await?;
        Ok(())
}
}
