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
                    .table(Alias::new("aegis_member_daily_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("analyzed")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("toxic")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("toxicity_milli")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emotion_analyzed")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("joy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sad")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("anger")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("fear")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("surprise")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("neutral")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("aegis_member_daily_stats_guild_id_guilds_fkey")
                    .from(Alias::new("aegis_member_daily_stats"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("aegis_member_daily_stats_guild_id_date_key_user_id_uniq")
                    .table(Alias::new("aegis_member_daily_stats"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("date_key"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_aegis_member_daily_stats_guild_id_user_id_date_key")
                    .table(Alias::new("aegis_member_daily_stats"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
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
                    .table(Alias::new("aegis_member_daily_stats"))
                    .name("aegis_member_daily_stats_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("aegis_member_daily_stats_guild_id_date_key_user_id_uniq").table(Alias::new("aegis_member_daily_stats")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_aegis_member_daily_stats_guild_id_user_id_date_key").table(Alias::new("aegis_member_daily_stats")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("aegis_member_daily_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
