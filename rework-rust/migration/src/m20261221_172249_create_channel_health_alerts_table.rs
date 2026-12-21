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
                    .table(Alias::new("channel_health_alerts"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelName")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("type"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ChannelHealthAlertType\"").into_iden(),
                                    variants: vec![
                                        Alias::new("SPLIT_SUGGESTED").into_iden(),
                                        Alias::new("SPLIT_AUTO").into_iden(),
                                        Alias::new("ARCHIVE_SUGGESTED").into_iden(),
                                        Alias::new("ARCHIVE_AUTO").into_iden(),
                                        Alias::new("MERGE_SUGGESTED").into_iden(),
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
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ChannelHealthAlertStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("APPLIED").into_iden(),
                                        Alias::new("DISMISSED").into_iden(),
                                        Alias::new("EXPIRED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PENDING"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("avgMsgPerHour"))
                            .double()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("avgMsgPerDay"))
                            .double()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("uniqueUsersAvg"))
                            .double()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("peakHour")).integer().null())
                    .col(
                        ColumnDef::new(Alias::new("analysisPeriod"))
                            .integer()
                            .not_null()
                            .default(14),
                    )
                    .col(
                        ColumnDef::new(Alias::new("confidence"))
                            .integer()
                            .not_null()
                            .default(50),
                    )
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("details")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("mergeTargetChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("mergeTargetChannelName"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("resultChannelId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("resolvedBy")).string().null())
                    .col(ColumnDef::new(Alias::new("resolvedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("resolvedNote")).string().null())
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
                            .name("channel_health_alerts_guildId_fkey")
                            .from(Alias::new("channel_health_alerts"), Alias::new("guildId"))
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
                    .name("channel_health_alerts_guildId_status_idx")
                    .table(Alias::new("channel_health_alerts"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_health_alerts_guildId_channelId_idx")
                    .table(Alias::new("channel_health_alerts"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("channelId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("channel_health_alerts_guildId_createdAt_idx")
                    .table(Alias::new("channel_health_alerts"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("channel_health_alerts"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
