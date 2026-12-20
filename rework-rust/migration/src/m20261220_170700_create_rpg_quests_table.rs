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
                    .table(Alias::new("rpg_quests"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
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
                            .default("📜"),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("objective"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("RpgQuestObjective").into_iden(),
                                    variants: vec![
                                        Alias::new("MONSTER_KILLS").into_iden(),
                                        Alias::new("BOSS_KILLS").into_iden(),
                                        Alias::new("RAID_ASSAULTS").into_iden(),
                                        Alias::new("RAID_DAMAGE").into_iden(),
                                        Alias::new("ITEMS_LOOTED").into_iden(),
                                        Alias::new("FISH_CAUGHT").into_iden(),
                                        Alias::new("ITEMS_CRAFTED").into_iden(),
                                        Alias::new("UPGRADES_SUCCEEDED").into_iden(),
                                        Alias::new("SHOP_PURCHASES").into_iden(),
                                        Alias::new("BLACK_MARKET_PURCHASES").into_iden(),
                                        Alias::new("COINS_SPENT").into_iden(),
                                        Alias::new("ADVENTURES_COMPLETED").into_iden(),
                                        Alias::new("DAILY_CLAIMS").into_iden(),
                                        Alias::new("TOWER_FLOORS").into_iden(),
                                        Alias::new("TOWER_MONSTER_KILLS").into_iden(),
                                        Alias::new("TOWER_BOSS_KILLS").into_iden(),
                                        Alias::new("SEND_MESSAGES").into_iden(),
                                        Alias::new("REPLY_MESSAGES").into_iden(),
                                        Alias::new("VOICE_MINUTES").into_iden(),
                                        Alias::new("REACT_MESSAGES").into_iden(),
                                        Alias::new("CREATE_THREADS").into_iden(),
                                        Alias::new("GIVE_REP").into_iden(),
                                        Alias::new("WIN_GAME").into_iden(),
                                        Alias::new("EARN_COINS").into_iden(),
                                        Alias::new("GIVEAWAYS_JOINED").into_iden(),
                                        Alias::new("GIVEAWAYS_WON").into_iden(),
                                        Alias::new("LEVEL_REACHED").into_iden(),
                                        Alias::new("XP_EARNED").into_iden(),
                                        Alias::new("ACTIVE_STREAK").into_iden(),
                                        Alias::new("ACTIVE_DAYS").into_iden(),
                                        Alias::new("INVITES").into_iden(),
                                        Alias::new("TICKETS_OPENED").into_iden(),
                                        Alias::new("SUGGESTIONS_SENT").into_iden(),
                                        Alias::new("QUESTS_COMPLETED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("target"))
                            .integer()
                            .not_null()
                            .default(10),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("scope"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("RpgQuestScope").into_iden(),
                                    variants: vec![
                                        Alias::new("MEMBER").into_iden(),
                                        Alias::new("TEAM").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("MEMBER"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("team_mode"))
                            .string()
                            .not_null()
                            .default("CLAN"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("repeatable"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("window_hours"))
                            .integer()
                            .not_null()
                            .default(24),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reward_coins"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reward_xp"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reward_clan_points"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(ColumnDef::new(Alias::new("conditions")).json().null())
                    .col(ColumnDef::new(Alias::new("rewards")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("prerequisite_quest_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("active_from"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("active_until"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updated_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("rpg_quests_guild_id_guilds_fkey")
                            .from(Alias::new("rpg_quests"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_quests_guild_id_name_uniq")
                    .table(Alias::new("rpg_quests"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_quests_guild_id_enabled")
                    .table(Alias::new("rpg_quests"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("rpg_quests")).to_owned())
            .await?;
        Ok(())
    }
}
