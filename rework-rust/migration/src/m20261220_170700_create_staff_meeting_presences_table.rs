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
                    .col(ColumnDef::new(Alias::new("meeting_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("staff_user_id"))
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
                                    name: Alias::new("PresenceStatus").into_iden(),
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
                    .col(
                        ColumnDef::new(Alias::new("check_in_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("note")).string().null())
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
                            .name("staff_meeting_presences_meeting_id_staff_meetings_fkey")
                            .from(
                                Alias::new("staff_meeting_presences"),
                                Alias::new("meeting_id"),
                            )
                            .to(Alias::new("staff_meetings"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_meeting_presences_staff_user_id_staff_members_fkey")
                            .from(
                                Alias::new("staff_meeting_presences"),
                                Alias::new("staff_user_id"),
                            )
                            .to(Alias::new("staff_members"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_meeting_presences_meeting_id_staff_user_id_uniq")
                    .table(Alias::new("staff_meeting_presences"))
                    .col(Alias::new("meeting_id"))
                    .col(Alias::new("staff_user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_meeting_presences_staff_user_id")
                    .table(Alias::new("staff_meeting_presences"))
                    .col(Alias::new("staff_user_id"))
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
