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
                    .table(Alias::new("linked_accounts"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user1_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user2_id")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("LinkedAccountType").into_iden(),
                                    variants: vec![
                                        Alias::new("MANUAL").into_iden(),
                                        Alias::new("AUTOMATIC").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("MANUAL"),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("LinkedAccountStatus").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("VALIDATED").into_iden(),
                                        Alias::new("REJECTED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("VALIDATED"),
                    )
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("metadata")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("linked_by_user_id"))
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
                            .name("linked_accounts_guild_id_guilds_fkey")
                            .from(Alias::new("linked_accounts"), Alias::new("guild_id"))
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
                    .name("linked_accounts_guild_id_user1_id_user2_id_uniq")
                    .table(Alias::new("linked_accounts"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user1_id"))
                    .col(Alias::new("user2_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_linked_accounts_guild_id_user1_id")
                    .table(Alias::new("linked_accounts"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user1_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_linked_accounts_guild_id_user2_id")
                    .table(Alias::new("linked_accounts"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user2_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("linked_accounts"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
