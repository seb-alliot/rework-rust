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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("clanId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("season")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_member_contributions_guildId_fkey")
                    .from(Alias::new("clan_member_contributions"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("clan_member_contributions_clanId_fkey")
                    .from(Alias::new("clan_member_contributions"), Alias::new("clanId"))
                    .to(Alias::new("clans"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_member_contributions_guildId_clanId_userId_season_key")
                    .table(Alias::new("clan_member_contributions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("clanId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("season"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_member_contributions_guildId_clanId_season_xp_idx")
                    .table(Alias::new("clan_member_contributions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("clanId"))
                    .col(Alias::new("season"))
                    .col(Alias::new("xp"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_clan_member_contributions_clanId")
                    .table(Alias::new("clan_member_contributions"))
                    .col(Alias::new("clanId"))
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
                    .name("clan_member_contributions_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("clan_member_contributions"))
                    .name("clan_member_contributions_clanId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("clan_member_contributions_guildId_clanId_userId_season_key").table(Alias::new("clan_member_contributions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("clan_member_contributions_guildId_clanId_season_xp_idx").table(Alias::new("clan_member_contributions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_clan_member_contributions_clanId").table(Alias::new("clan_member_contributions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("clan_member_contributions"))
                .to_owned())
            .await?;
        Ok(())
}
}
