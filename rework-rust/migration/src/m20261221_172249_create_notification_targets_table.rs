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
                    .table(Alias::new("notification_targets"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("featureConfigId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("targetType"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"NotificationTargetType\"").into_iden(),
                                    variants: vec![
                                        Alias::new("DISCORD_CHANNEL").into_iden(),
                                        Alias::new("DISCORD_ROLE").into_iden(),
                                        Alias::new("DM_STAFF_ROLE").into_iden(),
                                        Alias::new("EMAIL").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("targetId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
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
                            .name("notification_targets_featureConfigId_fkey")
                            .from(
                                Alias::new("notification_targets"),
                                Alias::new("featureConfigId"),
                            )
                            .to(Alias::new("dashboard_feature_configs"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("notification_targets_guildId_featureConfigId_idx")
                    .table(Alias::new("notification_targets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("featureConfigId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_notification_targets_featureConfigId")
                    .table(Alias::new("notification_targets"))
                    .col(Alias::new("featureConfigId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("notification_targets"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
