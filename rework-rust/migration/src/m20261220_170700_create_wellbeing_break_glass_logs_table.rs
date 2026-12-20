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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("actor_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("actor_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("case_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("subject_user_id"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("reason")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("APPROVED"),
                    )
                    .col(ColumnDef::new(Alias::new("approved_by_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("approved_by_name"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("decided_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("ended_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("ended_by_name")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("ended_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("expires_at"))
                            .timestamp_with_time_zone()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("wellbeing_break_glass_logs_guild_id_guilds_fkey")
                            .from(
                                Alias::new("wellbeing_break_glass_logs"),
                                Alias::new("guild_id"),
                            )
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wellbeing_break_glass_logs_guild_id_actor_id_expires_at")
                    .table(Alias::new("wellbeing_break_glass_logs"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("actor_id"))
                    .col(Alias::new("expires_at"))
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
