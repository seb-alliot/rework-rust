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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("analyzed")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("toxic")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("toxicityMilli")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("emotionAnalyzed")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("joy")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sad")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("anger")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("fear")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("surprise")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("neutral")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .primary_key(Index::create().col(Alias::new("guildId")).col(Alias::new("dateKey")).col(Alias::new("userId")))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("aegis_member_daily_stats_guildId_fkey")
                    .from(Alias::new("aegis_member_daily_stats"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("aegis_member_daily_stats_guildId_userId_dateKey_idx")
                    .table(Alias::new("aegis_member_daily_stats"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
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
                    .table(Alias::new("aegis_member_daily_stats"))
                    .name("aegis_member_daily_stats_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("aegis_member_daily_stats_guildId_userId_dateKey_idx").table(Alias::new("aegis_member_daily_stats")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("aegis_member_daily_stats"))
                .to_owned())
            .await?;
        Ok(())
}
}
