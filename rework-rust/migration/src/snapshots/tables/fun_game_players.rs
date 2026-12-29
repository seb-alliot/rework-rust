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
                    .table(Alias::new("fun_game_players"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("game")).string().not_null())
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("rewardedDay")).string().null())
                    .col(ColumnDef::new(Alias::new("rewardedToday")).integer().not_null().default(0))
                    .primary_key(Index::create().col(Alias::new("guildId")).col(Alias::new("userId")).col(Alias::new("game")))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("fun_game_players_guildId_fkey")
                    .from(Alias::new("fun_game_players"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("fun_game_players_guildId_game_score_idx")
                    .table(Alias::new("fun_game_players"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("game"))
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
                    .table(Alias::new("fun_game_players"))
                    .name("fun_game_players_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("fun_game_players_guildId_game_score_idx").table(Alias::new("fun_game_players")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("fun_game_players"))
                .to_owned())
            .await?;
        Ok(())
}
}
