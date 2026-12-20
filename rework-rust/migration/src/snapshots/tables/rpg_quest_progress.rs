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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("quest_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("window_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("team_key")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("current")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("target")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("IN_PROGRESS"))
                    .col(ColumnDef::new(Alias::new("completions")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("completed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("claimed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_quest_progress_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_quest_progress"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_quest_progress_quest_id_rpg_quests_fkey")
                    .from(Alias::new("rpg_quest_progress"), Alias::new("quest_id"))
                    .to(Alias::new("rpg_quests"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_quest_progress_quest_id_user_id_window_key_team_key_uniq")
                    .table(Alias::new("rpg_quest_progress"))
                    .col(Alias::new("quest_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("window_key"))
                    .col(Alias::new("team_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_quest_progress_guild_id_user_id_window_key")
                    .table(Alias::new("rpg_quest_progress"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("window_key"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_quest_progress_quest_id_window_key_team_key")
                    .table(Alias::new("rpg_quest_progress"))
                    .col(Alias::new("quest_id"))
                    .col(Alias::new("window_key"))
                    .col(Alias::new("team_key"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_quest_progress_quest_id_user_id_claimed_at")
                    .table(Alias::new("rpg_quest_progress"))
                    .col(Alias::new("quest_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("claimed_at"))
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
                    .name("rpg_quest_progress_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_quest_progress"))
                    .name("rpg_quest_progress_quest_id_rpg_quests_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_quest_progress_quest_id_user_id_window_key_team_key_uniq").table(Alias::new("rpg_quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_quest_progress_guild_id_user_id_window_key").table(Alias::new("rpg_quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_quest_progress_quest_id_window_key_team_key").table(Alias::new("rpg_quest_progress")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_quest_progress_quest_id_user_id_claimed_at").table(Alias::new("rpg_quest_progress")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_quest_progress"))
                .to_owned())
            .await?;
        Ok(())
}
}
