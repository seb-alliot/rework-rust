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
                    .table(Alias::new("custom_bot_configs"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("guild_id"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("bot_token")).string().null())
                    .col(ColumnDef::new(Alias::new("bot_client_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("bot_client_secret"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("bot_name")).string().null())
                    .col(ColumnDef::new(Alias::new("bot_avatar_url")).string().null())
                    .col(ColumnDef::new(Alias::new("bot_banner_url")).string().null())
                    .col(ColumnDef::new(Alias::new("bot_bio")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("bot_status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("BotStatusType").into_iden(),
                                    variants: vec![
                                        Alias::new("ONLINE").into_iden(),
                                        Alias::new("IDLE").into_iden(),
                                        Alias::new("DND").into_iden(),
                                        Alias::new("INVISIBLE").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("ONLINE"),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("activity_type"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("BotActivityType").into_iden(),
                                    variants: vec![
                                        Alias::new("NONE").into_iden(),
                                        Alias::new("PLAYING").into_iden(),
                                        Alias::new("STREAMING").into_iden(),
                                        Alias::new("LISTENING").into_iden(),
                                        Alias::new("WATCHING").into_iden(),
                                        Alias::new("COMPETING").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("NONE"),
                    )
                    .col(ColumnDef::new(Alias::new("activity_text")).string().null())
                    .col(ColumnDef::new(Alias::new("activity_url")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("custom_dashboard_url"))
                            .string()
                            .null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("custom_domain_verified_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("custom_domain_only"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("is_running"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("last_started_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("last_error")).string().null())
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
                            .name("custom_bot_configs_guild_id_guilds_fkey")
                            .from(Alias::new("custom_bot_configs"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("custom_bot_configs"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
