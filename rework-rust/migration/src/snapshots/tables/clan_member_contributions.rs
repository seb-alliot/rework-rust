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
                    .table(Alias::new("clan_member_contributions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("clan_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("season")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_member_contributions_guild_id_guilds_fkey")
                    .from(Alias::new("clan_member_contributions"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_member_contributions_clan_id_clans_fkey")
                    .from(Alias::new("clan_member_contributions"), Alias::new("clan_id"))
                    .to(Alias::new("clans"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_member_contributions_guild_id_clan_id_user_id_season_uniq")
                    .table(Alias::new("clan_member_contributions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("clan_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("season"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_clan_member_contributions_guild_id_clan_id_season_xp")
                    .table(Alias::new("clan_member_contributions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("clan_id"))
                    .col(Alias::new("season"))
                    .col(Alias::new("xp"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_clan_member_contributions_clan_id")
                    .table(Alias::new("clan_member_contributions"))
                    .col(Alias::new("clan_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_member_contributions"))
                    .name("clan_member_contributions_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_member_contributions"))
                    .name("clan_member_contributions_clan_id_clans_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("clan_member_contributions_guild_id_clan_id_user_id_season_uniq").table(Alias::new("clan_member_contributions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_clan_member_contributions_guild_id_clan_id_season_xp").table(Alias::new("clan_member_contributions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_clan_member_contributions_clan_id").table(Alias::new("clan_member_contributions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("clan_member_contributions"))
                .to_owned())
            .await?;
        Ok(())
}
}
