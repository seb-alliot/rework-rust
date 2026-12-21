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
                    .table(Alias::new("rpg_monsters"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("description"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("emoji"))
                            .string()
                            .not_null()
                            .default("👹"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("level"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(
                        ColumnDef::new(Alias::new("health"))
                            .integer()
                            .not_null()
                            .default(50),
                    )
                    .col(
                        ColumnDef::new(Alias::new("attack"))
                            .integer()
                            .not_null()
                            .default(8),
                    )
                    .col(
                        ColumnDef::new(Alias::new("defense"))
                            .integer()
                            .not_null()
                            .default(5),
                    )
                    .col(
                        ColumnDef::new(Alias::new("speed"))
                            .integer()
                            .not_null()
                            .default(5),
                    )
                    .col(
                        ColumnDef::new(Alias::new("xpReward"))
                            .integer()
                            .not_null()
                            .default(20),
                    )
                    .col(
                        ColumnDef::new(Alias::new("coinReward"))
                            .integer()
                            .not_null()
                            .default(10),
                    )
                    .col(
                        ColumnDef::new(Alias::new("drops"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("isBoss"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("bossRespawnHours"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("clanPoints"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("firstKillCoinReward"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("firstKillXpReward"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("firstKillItemName"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("firstKillClanPoints"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("firstKillRoleId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("firstKillTitleId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("winTitleId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_monsters_firstKillTitleId_fkey")
                            .from(Alias::new("rpg_monsters"), Alias::new("firstKillTitleId"))
                            .to(Alias::new("rpg_titles"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_monsters_winTitleId_fkey")
                            .from(Alias::new("rpg_monsters"), Alias::new("winTitleId"))
                            .to(Alias::new("rpg_titles"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_monsters_guildId_fkey")
                            .from(Alias::new("rpg_monsters"), Alias::new("guildId"))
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
                    .name("rpg_monsters_guildId_name_key")
                    .table(Alias::new("rpg_monsters"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_monsters_firstKillTitleId")
                    .table(Alias::new("rpg_monsters"))
                    .col(Alias::new("firstKillTitleId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_monsters_winTitleId")
                    .table(Alias::new("rpg_monsters"))
                    .col(Alias::new("winTitleId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("rpg_monsters")).to_owned())
            .await?;
        Ok(())
    }
}
