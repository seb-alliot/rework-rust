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
                    .table(Alias::new("staff_meeting_presences"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("meetingId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("staffUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"PresenceStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PRESENT").into_iden(),
                                        Alias::new("EXCUSED").into_iden(),
                                        Alias::new("ABSENT").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("ABSENT"),
                    )
                    .col(ColumnDef::new(Alias::new("checkInAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("note")).string().null())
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
                            .name("staff_meeting_presences_meetingId_fkey")
                            .from(
                                Alias::new("staff_meeting_presences"),
                                Alias::new("meetingId"),
                            )
                            .to(Alias::new("staff_meetings"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_meeting_presences_staffUserId_fkey")
                            .from(
                                Alias::new("staff_meeting_presences"),
                                Alias::new("staffUserId"),
                            )
                            .to(Alias::new("staff_members"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_meeting_presences_meetingId_staffUserId_key")
                    .table(Alias::new("staff_meeting_presences"))
                    .col(Alias::new("meetingId"))
                    .col(Alias::new("staffUserId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_meeting_presences_staffUserId")
                    .table(Alias::new("staff_meeting_presences"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("staff_meeting_presences"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
