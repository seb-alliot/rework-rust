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
                    .table(Alias::new("voice_co_presence_daily_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userIdA")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userIdB")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("minutes")).integer().not_null().default(0))
                    .primary_key(Index::create().col(Alias::new("guildId")).col(Alias::new("userIdA")).col(Alias::new("userIdB")).col(Alias::new("dateKey")))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("voice_co_presence_daily_stats_guildId_fkey")
                    .from(Alias::new("voice_co_presence_daily_stats"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("voice_co_presence_daily_stats_userIdA_idx")
                    .table(Alias::new("voice_co_presence_daily_stats"))
                    .col(Alias::new("userIdA"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("voice_co_presence_daily_stats_userIdB_idx")
                    .table(Alias::new("voice_co_presence_daily_stats"))
                    .col(Alias::new("userIdB"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("voice_co_presence_daily_stats_dateKey_idx")
                    .table(Alias::new("voice_co_presence_daily_stats"))
                    .col(Alias::new("dateKey"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("voice_co_presence_daily_stats"))
                    .name("voice_co_presence_daily_stats_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("voice_co_presence_daily_stats_userIdA_idx").table(Alias::new("voice_co_presence_daily_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("voice_co_presence_daily_stats_userIdB_idx").table(Alias::new("voice_co_presence_daily_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("voice_co_presence_daily_stats_dateKey_idx").table(Alias::new("voice_co_presence_daily_stats")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("voice_co_presence_daily_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
