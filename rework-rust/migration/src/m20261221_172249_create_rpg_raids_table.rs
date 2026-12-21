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
                    .table(Alias::new("rpg_raids"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("bossId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("SCHEDULED"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("teamMode"))
                            .string()
                            .not_null()
                            .default("CLAN"),
                    )
                    .col(ColumnDef::new(Alias::new("bossName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("bossEmoji")).string().not_null())
                    .col(ColumnDef::new(Alias::new("bossLevel")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("bossAttack"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("bossDefense"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("bossSpeed")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("bossSpells"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("healthPerMember"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("healthFloor"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("healthCap")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("assaultsPerMember"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("boughtAssaultsMax"))
                            .integer()
                            .not_null()
                            .default(3),
                    )
                    .col(
                        ColumnDef::new(Alias::new("consolationShare"))
                            .integer()
                            .not_null()
                            .default(25),
                    )
                    .col(
                        ColumnDef::new(Alias::new("energyCost"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("xpReward")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("coinReward"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("clanPoints"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("opensAt")).date_time().not_null())
                    .col(
                        ColumnDef::new(Alias::new("closesAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("announcedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("resolvedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("announceChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("announceMessageId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_raids_guildId_fkey")
                            .from(Alias::new("rpg_raids"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_raids_bossId_fkey")
                            .from(Alias::new("rpg_raids"), Alias::new("bossId"))
                            .to(Alias::new("rpg_raid_bosses"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_raids_guildId_opensAt_idx")
                    .table(Alias::new("rpg_raids"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("opensAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_raids_guildId_status_idx")
                    .table(Alias::new("rpg_raids"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_raids_bossId")
                    .table(Alias::new("rpg_raids"))
                    .col(Alias::new("bossId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("rpg_raids")).to_owned())
            .await?;
        Ok(())
    }
}
