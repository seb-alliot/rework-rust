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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("clan_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("week_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("posted_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_weekly_digests_guild_id_guilds_fkey")
                    .from(Alias::new("clan_weekly_digests"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_weekly_digests_clan_id_clans_fkey")
                    .from(Alias::new("clan_weekly_digests"), Alias::new("clan_id"))
                    .to(Alias::new("clans"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_weekly_digests_clan_id_week_key_uniq")
                    .table(Alias::new("clan_weekly_digests"))
                    .col(Alias::new("clan_id"))
                    .col(Alias::new("week_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_clan_weekly_digests_guild_id_week_key")
                    .table(Alias::new("clan_weekly_digests"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("week_key"))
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
                    .name("clan_weekly_digests_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_weekly_digests"))
                    .name("clan_weekly_digests_clan_id_clans_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("clan_weekly_digests_clan_id_week_key_uniq").table(Alias::new("clan_weekly_digests")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_clan_weekly_digests_guild_id_week_key").table(Alias::new("clan_weekly_digests")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("clan_weekly_digests"))
                .to_owned())
            .await?;
        Ok(())
}
}
