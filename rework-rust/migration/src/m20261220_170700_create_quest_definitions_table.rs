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
                    .table(Alias::new("quest_definitions"))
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
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("QuestType").into_iden(),
                                    variants: vec![
                                        Alias::new("SEND_MESSAGES").into_iden(),
                                        Alias::new("VOICE_MINUTES").into_iden(),
                                        Alias::new("REACT_MESSAGES").into_iden(),
                                        Alias::new("WIN_GAME").into_iden(),
                                        Alias::new("EARN_COINS").into_iden(),
                                        Alias::new("GIVE_REP").into_iden(),
                                        Alias::new("CREATE_THREADS").into_iden(),
                                        Alias::new("REPLY_MESSAGES").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("frequency"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("QuestFrequency").into_iden(),
                                    variants: vec![
                                        Alias::new("DAILY").into_iden(),
                                        Alias::new("WEEKLY").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("DAILY"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("target"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(ColumnDef::new(Alias::new("conditions")).json().null())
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
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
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
                            .name("quest_definitions_guild_id_guilds_fkey")
                            .from(Alias::new("quest_definitions"), Alias::new("guild_id"))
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
                    .name("idx_quest_definitions_guild_id_enabled")
                    .table(Alias::new("quest_definitions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_quest_definitions_guild_id_frequency")
                    .table(Alias::new("quest_definitions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("frequency"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("quest_definitions"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
