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
                    .table(Alias::new("wellbeing_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("teamRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("teamUserIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("directorRoleIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("directorUserIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("requireReason")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("alertChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("alertUserIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("alertEvents")).array(ColumnType::Text).null().default("{\"BREAK_GLASS\",\"EMERGENCY_READ\",\"CONFIG_CHANGE\",\"REPORT\",\"REMINDER\",\"MEMBERSHIP_CHANGE\",\"PURGE_SOON\",\"UNUSUAL_ACCESS\",\"DISSOLUTION\",\"DISTRESS\"}"))
                    .col(ColumnDef::new(Alias::new("breakGlassApproval")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("reportEnabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("staleCriticalDays")).integer().not_null().default(7))
                    .col(ColumnDef::new(Alias::new("resources")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("accessReviewedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("accessReviewSentAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("backupUserId")).string().null())
                    .col(ColumnDef::new(Alias::new("digestSentAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("dissolutionAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("dissolutionById")).string().null())
                    .col(ColumnDef::new(Alias::new("dissolutionByName")).string().null())
                    .col(ColumnDef::new(Alias::new("dissolutionKind")).string().null())
                    .col(ColumnDef::new(Alias::new("crisisProtocol")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("followUpDays")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("sanctionSignal")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("distressWatch")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("networkPool")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("profileRetentionMonths")).integer().not_null().default(12))
                    .col(ColumnDef::new(Alias::new("boardColumns")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("caseCategories")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("crisisTasks")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("taskPlans")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("caseTags")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("noteTemplates")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .foreign_key(
                        ForeignKey::create()
                            .name("wellbeing_configs_guildId_fkey")
                            .from(Alias::new("wellbeing_configs"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade)
                    )
                    .to_owned()
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("wellbeing_configs"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
