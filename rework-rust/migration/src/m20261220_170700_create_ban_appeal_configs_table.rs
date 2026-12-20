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
                    .table(Alias::new("ban_appeal_configs"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("guild_id"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("form_id")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("staff_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("invite_channel_id"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("cooldown_days"))
                            .integer()
                            .not_null()
                            .default(30),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealable_types"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(
                                manager,
                                "[\"BAN\"]",
                            )),
                    )
                    .col(
                        ColumnDef::new(Alias::new("max_sanctions_per_appeal"))
                            .integer()
                            .not_null()
                            .default(3),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appeal_window_days"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("cooldown_by_type")).json().null())
                    .col(ColumnDef::new(Alias::new("form_id_by_type")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("notify_on_sanction_dm"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("exclude_issuing_moderator"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notify_issuing_moderator"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appeal_verification"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appeal_save_ip"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appeal_save_device"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("appeal_verification_level"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("BanAppealConfigVerificationLevel")
                                        .into_iden(),
                                    variants: vec![
                                        Alias::new("LINK").into_iden(),
                                        Alias::new("LOW").into_iden(),
                                        Alias::new("MEDIUM").into_iden(),
                                        Alias::new("HIGH").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("HIGH"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notify_on_ban_dm"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("welcome_text")).string().null())
                    .col(ColumnDef::new(Alias::new("accept_message")).string().null())
                    .col(ColumnDef::new(Alias::new("deny_message")).string().null())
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
                            .name("ban_appeal_configs_form_id_custom_forms_fkey")
                            .from(Alias::new("ban_appeal_configs"), Alias::new("form_id"))
                            .to(Alias::new("custom_forms"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("ban_appeal_configs_guild_id_guilds_fkey")
                            .from(Alias::new("ban_appeal_configs"), Alias::new("guild_id"))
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
                    .name("idx_ban_appeal_configs_form_id")
                    .table(Alias::new("ban_appeal_configs"))
                    .col(Alias::new("form_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("ban_appeal_configs"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
