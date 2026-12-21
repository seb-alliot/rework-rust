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
                    .table(Alias::new("custom_forms"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("isActive"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("isRecruitment"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("requiresDiscordAuth"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("maxSubmissionsPerUser"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("closesAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("maxSubmissions"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("structure")).json().not_null())
                    .col(ColumnDef::new(Alias::new("theme")).json().null())
                    .col(ColumnDef::new(Alias::new("customCss")).string().null())
                    .col(ColumnDef::new(Alias::new("hierarchyId")).string().null())
                    .col(ColumnDef::new(Alias::new("recruitmentFlow")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("maxPendingCandidatures"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("maxAcceptedCandidatures"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("acceptedCapMode"))
                            .string()
                            .not_null()
                            .default("RESET"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("acceptedCount"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("autoClosedReason"))
                            .string()
                            .null(),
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
                            .name("custom_forms_guildId_fkey")
                            .from(Alias::new("custom_forms"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("custom_forms_hierarchyId_fkey")
                            .from(Alias::new("custom_forms"), Alias::new("hierarchyId"))
                            .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("custom_forms_guildId_idx")
                    .table(Alias::new("custom_forms"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("custom_forms_hierarchyId_idx")
                    .table(Alias::new("custom_forms"))
                    .col(Alias::new("hierarchyId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("custom_forms")).to_owned())
            .await?;
        Ok(())
    }
}
