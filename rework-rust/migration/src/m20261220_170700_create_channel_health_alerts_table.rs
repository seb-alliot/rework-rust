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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_name")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("ChannelHealthAlertType").into_iden(),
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
                                    name: Alias::new("ChannelHealthAlertStatus").into_iden(),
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
                        ColumnDef::new(Alias::new("avg_msg_per_hour"))
                            .double()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("avg_msg_per_day"))
                            .double()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("unique_users_avg"))
                            .double()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("peak_hour")).integer().null())
                    .col(
                        ColumnDef::new(Alias::new("analysis_period"))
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
                        ColumnDef::new(Alias::new("merge_target_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("merge_target_channel_name"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("result_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("resolved_by")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("resolved_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("resolved_note")).string().null())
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
                            .name("channel_health_alerts_guild_id_guilds_fkey")
                            .from(Alias::new("channel_health_alerts"), Alias::new("guild_id"))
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
                    .name("idx_channel_health_alerts_guild_id_status")
                    .table(Alias::new("channel_health_alerts"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_channel_health_alerts_guild_id_channel_id")
                    .table(Alias::new("channel_health_alerts"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("channel_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_channel_health_alerts_guild_id_created_at")
                    .table(Alias::new("channel_health_alerts"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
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
