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
                    .table(Alias::new("staff_meetings"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("scheduledAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("endedAt")).date_time().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"MeetingStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("SCHEDULED").into_iden(),
                                        Alias::new("IN_PROGRESS").into_iden(),
                                        Alias::new("COMPLETED").into_iden(),
                                        Alias::new("CANCELED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("SCHEDULED"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdByUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("discordMessageId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("discordEventId")).string().null())
                    .col(ColumnDef::new(Alias::new("voiceChannelId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("notificationSentAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notificationEndSentAt"))
                            .date_time()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("timezone")).string().null())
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
                            .name("staff_meetings_guildId_fkey")
                            .from(Alias::new("staff_meetings"), Alias::new("guildId"))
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
                    .name("staff_meetings_guildId_scheduledAt_idx")
                    .table(Alias::new("staff_meetings"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("scheduledAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("staff_meetings")).to_owned())
            .await?;
        Ok(())
    }
}
