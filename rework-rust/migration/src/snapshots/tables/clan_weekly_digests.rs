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
                    .table(Alias::new("clan_weekly_digests"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("clanId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("weekKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("postedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_weekly_digests_guildId_fkey")
                    .from(Alias::new("clan_weekly_digests"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_weekly_digests_clanId_fkey")
                    .from(Alias::new("clan_weekly_digests"), Alias::new("clanId"))
                    .to(Alias::new("clans"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_weekly_digests_clanId_weekKey_key")
                    .table(Alias::new("clan_weekly_digests"))
                    .col(Alias::new("clanId"))
                    .col(Alias::new("weekKey"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_weekly_digests_guildId_weekKey_idx")
                    .table(Alias::new("clan_weekly_digests"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("weekKey"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_weekly_digests"))
                    .name("clan_weekly_digests_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_weekly_digests"))
                    .name("clan_weekly_digests_clanId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("clan_weekly_digests_clanId_weekKey_key").table(Alias::new("clan_weekly_digests")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("clan_weekly_digests_guildId_weekKey_idx").table(Alias::new("clan_weekly_digests")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("clan_weekly_digests"))
                .to_owned())
            .await?;
        Ok(())
}
}
