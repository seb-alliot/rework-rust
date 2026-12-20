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
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id_a")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id_b")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("minutes")).integer().not_null().default(0))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("voice_co_presence_daily_stats_guild_id_guilds_fkey")
                    .from(Alias::new("voice_co_presence_daily_stats"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("voice_co_presence_daily_stats_key")
                    .table(Alias::new("voice_co_presence_daily_stats"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id_a"))
                    .col(Alias::new("user_id_b"))
                    .col(Alias::new("date_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_voice_co_presence_daily_stats_user_id_a")
                    .table(Alias::new("voice_co_presence_daily_stats"))
                    .col(Alias::new("user_id_a"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_voice_co_presence_daily_stats_user_id_b")
                    .table(Alias::new("voice_co_presence_daily_stats"))
                    .col(Alias::new("user_id_b"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_voice_co_presence_daily_stats_date_key")
                    .table(Alias::new("voice_co_presence_daily_stats"))
                    .col(Alias::new("date_key"))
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
                    .name("voice_co_presence_daily_stats_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("voice_co_presence_daily_stats_key").table(Alias::new("voice_co_presence_daily_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_voice_co_presence_daily_stats_user_id_a").table(Alias::new("voice_co_presence_daily_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_voice_co_presence_daily_stats_user_id_b").table(Alias::new("voice_co_presence_daily_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_voice_co_presence_daily_stats_date_key").table(Alias::new("voice_co_presence_daily_stats")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("voice_co_presence_daily_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
