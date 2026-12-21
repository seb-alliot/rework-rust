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
                    .table(Alias::new("member_levels"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("lastXpGain")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("dailyXp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("dailyXpDate")).string().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_levels_guildId_fkey")
                    .from(Alias::new("member_levels"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_levels_guildId_userId_key")
                    .table(Alias::new("member_levels"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_levels_guildId_xp_idx")
                    .table(Alias::new("member_levels"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("xp"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_levels_userId_idx")
                    .table(Alias::new("member_levels"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("member_levels"))
                    .name("member_levels_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_levels_guildId_userId_key").table(Alias::new("member_levels")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_levels_guildId_xp_idx").table(Alias::new("member_levels")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("member_levels_userId_idx").table(Alias::new("member_levels")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_levels"))
                .to_owned())
            .await?;
        Ok(())
}
}
