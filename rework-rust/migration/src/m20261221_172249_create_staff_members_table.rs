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
                    .table(Alias::new("staff_members"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("grade"))
                            .string()
                            .not_null()
                            .default("Staff"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("joinedStaffAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("currentRoleStartedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("userTag")).string().null())
                    .col(ColumnDef::new(Alias::new("username")).string().null())
                    .col(ColumnDef::new(Alias::new("displayName")).string().null())
                    .col(ColumnDef::new(Alias::new("avatarUrl")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("isTutor"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("generalClearanceId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("poleClearances"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("icalTokenVersion"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("suspendedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("suspendedReason"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("suspendedById")).string().null())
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
                            .name("staff_members_guildId_fkey")
                            .from(Alias::new("staff_members"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_members_generalClearanceId_fkey")
                            .from(
                                Alias::new("staff_members"),
                                Alias::new("generalClearanceId"),
                            )
                            .to(Alias::new("staff_clearance_levels"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_members_guildId_userId_key")
                    .table(Alias::new("staff_members"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_members_guildId_grade_idx")
                    .table(Alias::new("staff_members"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("grade"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_members_guildId_joinedStaffAt_idx")
                    .table(Alias::new("staff_members"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("joinedStaffAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_members_generalClearanceId")
                    .table(Alias::new("staff_members"))
                    .col(Alias::new("generalClearanceId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("staff_members")).to_owned())
            .await?;
        Ok(())
    }
}
