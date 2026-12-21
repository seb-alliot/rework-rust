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
                        ColumnDef::new(Alias::new("guildId"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("botToken")).string().null())
                    .col(ColumnDef::new(Alias::new("botClientId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("botClientSecret"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("botName")).string().null())
                    .col(ColumnDef::new(Alias::new("botAvatarUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("botBannerUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("botBio")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("botStatus"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"BotStatusType\"").into_iden(),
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
                            Alias::new("activityType"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"BotActivityType\"").into_iden(),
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
                    .col(ColumnDef::new(Alias::new("activityText")).string().null())
                    .col(ColumnDef::new(Alias::new("activityUrl")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("customDashboardUrl"))
                            .string()
                            .null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("customDomainVerifiedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("customDomainOnly"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("isRunning"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("lastStartedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("lastError")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("custom_bot_configs_guildId_fkey")
                            .from(Alias::new("custom_bot_configs"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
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
