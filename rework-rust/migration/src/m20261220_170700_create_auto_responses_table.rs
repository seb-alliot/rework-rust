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
                    .table(Alias::new("auto_responses"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("trigger_type"))
                            .string()
                            .not_null()
                            .default("MESSAGE"),
                    )
                    .col(ColumnDef::new(Alias::new("trigger")).string().not_null())
                    .col(ColumnDef::new(Alias::new("response")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("match_type"))
                            .string()
                            .not_null()
                            .default("CONTAINS"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(ColumnDef::new(Alias::new("role_id_to_add")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("role_id_to_remove"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("delete_trigger"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("close_ticket"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reject_form"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("allowed_role_ids"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("banned_role_ids"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("allowed_channel_ids"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("banned_channel_ids"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(ColumnDef::new(Alias::new("form_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("form_question_label"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("ticket_type_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("ticket_question_label"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("reactions"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(ColumnDef::new(Alias::new("actions")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("response_destination"))
                            .string()
                            .not_null()
                            .default("DM"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("response_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("relay_to_staff_server"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("cooldown_seconds"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("cooldown_scope"))
                            .string()
                            .not_null()
                            .default("CHANNEL"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("usage_count"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("last_used_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("auto_responses_guild_id_guilds_fkey")
                            .from(Alias::new("auto_responses"), Alias::new("guild_id"))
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
                    .name("idx_auto_responses_guild_id")
                    .table(Alias::new("auto_responses"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("auto_responses")).to_owned())
            .await?;
        Ok(())
    }
}
