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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("is_active"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("is_recruitment"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("requires_discord_auth"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("max_submissions_per_user"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("closes_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("max_submissions"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("structure")).json().not_null())
                    .col(ColumnDef::new(Alias::new("theme")).json().null())
                    .col(ColumnDef::new(Alias::new("custom_css")).string().null())
                    .col(ColumnDef::new(Alias::new("hierarchy_id")).string().null())
                    .col(ColumnDef::new(Alias::new("recruitment_flow")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("max_pending_candidatures"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("max_accepted_candidatures"))
                            .integer()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("accepted_cap_mode"))
                            .string()
                            .not_null()
                            .default("RESET"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("accepted_count"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("auto_closed_reason"))
                            .string()
                            .null(),
                    )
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
                            .name("custom_forms_guild_id_guilds_fkey")
                            .from(Alias::new("custom_forms"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("custom_forms_hierarchy_id_staff_hierarchies_fkey")
                            .from(Alias::new("custom_forms"), Alias::new("hierarchy_id"))
                            .to(Alias::new("staff_hierarchies"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_custom_forms_guild_id")
                    .table(Alias::new("custom_forms"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_custom_forms_hierarchy_id")
                    .table(Alias::new("custom_forms"))
                    .col(Alias::new("hierarchy_id"))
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
