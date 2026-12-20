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
                    .table(Alias::new("fun_counting_players"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("correct")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("failed")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null().default(0))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("fun_counting_players_guild_id_guilds_fkey")
                    .from(Alias::new("fun_counting_players"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("fun_counting_players_guild_id_user_id_uniq")
                    .table(Alias::new("fun_counting_players"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_fun_counting_players_guild_id_score")
                    .table(Alias::new("fun_counting_players"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("score"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("fun_counting_players"))
                    .name("fun_counting_players_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("fun_counting_players_guild_id_user_id_uniq").table(Alias::new("fun_counting_players")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_fun_counting_players_guild_id_score").table(Alias::new("fun_counting_players")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("fun_counting_players"))
                .to_owned())
            .await?;
        Ok(())
}
}
