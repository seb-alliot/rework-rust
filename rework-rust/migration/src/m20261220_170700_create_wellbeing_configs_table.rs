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
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null().unique_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("team_role_ids")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("team_user_ids")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("director_role_ids")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("director_user_ids")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("require_reason")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("alert_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("alert_user_ids")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("alert_events")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[\"BREAK_GLASS\",\"EMERGENCY_READ\",\"CONFIG_CHANGE\",\"REPORT\",\"REMINDER\",\"MEMBERSHIP_CHANGE\",\"PURGE_SOON\",\"UNUSUAL_ACCESS\",\"DISSOLUTION\",\"DISTRESS\"]")))
                    .col(ColumnDef::new(Alias::new("break_glass_approval")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("report_enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("stale_critical_days")).integer().not_null().default(7))
                    .col(ColumnDef::new(Alias::new("resources")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("access_reviewed_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("access_review_sent_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("backup_user_id")).string().null())
                    .col(ColumnDef::new(Alias::new("digest_sent_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("dissolution_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("dissolution_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("dissolution_by_name")).string().null())
                    .col(ColumnDef::new(Alias::new("dissolution_kind")).string().null())
                    .col(ColumnDef::new(Alias::new("crisis_protocol")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("follow_up_days")).integer().not_null().default(30))
                    .col(ColumnDef::new(Alias::new("sanction_signal")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("distress_watch")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("network_pool")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("profile_retention_months")).integer().not_null().default(12))
                    .col(ColumnDef::new(Alias::new("board_columns")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("case_categories")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("crisis_tasks")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("task_plans")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("case_tags")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("note_templates")).json().not_null().default(runique_cli::migration::runtime::text_default(manager, "[]")))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .foreign_key(
                        ForeignKey::create()
                            .name("wellbeing_configs_guild_id_guilds_fkey")
                            .from(Alias::new("wellbeing_configs"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction)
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
