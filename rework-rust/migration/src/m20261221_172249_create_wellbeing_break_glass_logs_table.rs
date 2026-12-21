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
                    .table(Alias::new("wellbeing_break_glass_logs"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("actorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("actorName")).string().not_null())
                    .col(ColumnDef::new(Alias::new("caseId")).string().null())
                    .col(ColumnDef::new(Alias::new("subjectUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("APPROVED"),
                    )
                    .col(ColumnDef::new(Alias::new("approvedById")).string().null())
                    .col(ColumnDef::new(Alias::new("approvedByName")).string().null())
                    .col(ColumnDef::new(Alias::new("decidedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("endedById")).string().null())
                    .col(ColumnDef::new(Alias::new("endedByName")).string().null())
                    .col(ColumnDef::new(Alias::new("endedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("expiresAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("wellbeing_break_glass_logs_guildId_fkey")
                            .from(
                                Alias::new("wellbeing_break_glass_logs"),
                                Alias::new("guildId"),
                            )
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
                    .name("wellbeing_break_glass_logs_guildId_actorId_expiresAt_idx")
                    .table(Alias::new("wellbeing_break_glass_logs"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("actorId"))
                    .col(Alias::new("expiresAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("wellbeing_break_glass_logs"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
