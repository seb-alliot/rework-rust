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
                    .table(Alias::new("code_police_rules"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("key"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("category"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("CodePoliceRuleCategory").into_iden(),
                                    variants: vec![
                                        Alias::new("SIGNAL").into_iden(),
                                        Alias::new("DANGER").into_iden(),
                                        Alias::new("LANGUAGE_FEEDBACK").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("match_type"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("CodePoliceMatchType").into_iden(),
                                    variants: vec![
                                        Alias::new("EXACT").into_iden(),
                                        Alias::new("REGEX").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("EXACT"),
                    )
                    .col(ColumnDef::new(Alias::new("language")).string().null())
                    .col(ColumnDef::new(Alias::new("pattern")).string().not_null())
                    .col(ColumnDef::new(Alias::new("label")).string().not_null())
                    .col(ColumnDef::new(Alias::new("feedback")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("severity"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("CodePoliceSeverity").into_iden(),
                                    variants: vec![
                                        Alias::new("INFO").into_iden(),
                                        Alias::new("WARNING").into_iden(),
                                        Alias::new("DANGER").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("WARNING"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("enabled"))
                            .boolean()
                            .not_null()
                            .default(true),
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
                            .name("code_police_rules_guild_id_guilds_fkey")
                            .from(Alias::new("code_police_rules"), Alias::new("guild_id"))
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
                    .name("idx_code_police_rules_guild_id_category")
                    .table(Alias::new("code_police_rules"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("category"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_code_police_rules_category_enabled")
                    .table(Alias::new("code_police_rules"))
                    .col(Alias::new("category"))
                    .col(Alias::new("enabled"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_code_police_rules_language")
                    .table(Alias::new("code_police_rules"))
                    .col(Alias::new("language"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("code_police_rules"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
