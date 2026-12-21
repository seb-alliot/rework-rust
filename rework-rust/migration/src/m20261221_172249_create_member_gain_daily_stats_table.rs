// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("member_gain_daily_stats"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("dateKey")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("xpGained"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("coinsGained"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("itemsCrafted"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reactionsReceived"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .primary_key(
                        Index::create()
                            .col(Alias::new("guildId"))
                            .col(Alias::new("userId"))
                            .col(Alias::new("dateKey")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("member_gain_daily_stats_guildId_fkey")
                            .from(Alias::new("member_gain_daily_stats"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_gain_daily_stats_userId_dateKey_idx")
                    .table(Alias::new("member_gain_daily_stats"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("dateKey"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_gain_daily_stats_dateKey_idx")
                    .table(Alias::new("member_gain_daily_stats"))
                    .col(Alias::new("dateKey"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("member_gain_daily_stats"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
