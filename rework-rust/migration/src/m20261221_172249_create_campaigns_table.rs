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
                    .table(Alias::new("campaigns"))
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
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"CampaignStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("DRAFT").into_iden(),
                                        Alias::new("SCHEDULED").into_iden(),
                                        Alias::new("RUNNING").into_iden(),
                                        Alias::new("COMPLETED").into_iden(),
                                        Alias::new("CANCELLED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("DRAFT"),
                    )
                    .col(ColumnDef::new(Alias::new("startAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("audienceRoleIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("audienceExcludeRoleIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("audienceMinLevel"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("audienceMinTenureDays"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("audienceInactiveDays"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("targetGuildIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(ColumnDef::new(Alias::new("inviteCode")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("createdByUserId"))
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
                            .name("campaigns_guildId_fkey")
                            .from(Alias::new("campaigns"), Alias::new("guildId"))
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
                    .name("campaigns_guildId_status_idx")
                    .table(Alias::new("campaigns"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("campaigns_status_startAt_idx")
                    .table(Alias::new("campaigns"))
                    .col(Alias::new("status"))
                    .col(Alias::new("startAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("campaigns")).to_owned())
            .await?;
        Ok(())
    }
}
