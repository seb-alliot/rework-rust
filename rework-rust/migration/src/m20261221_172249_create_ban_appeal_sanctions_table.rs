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
                    .table(Alias::new("ban_appeal_sanctions"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("appealId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sanctionId")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("sanctionType"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"SanctionType\"").into_iden(),
                                    variants: vec![
                                        Alias::new("WARN").into_iden(),
                                        Alias::new("KICK").into_iden(),
                                        Alias::new("TIMEOUT").into_iden(),
                                        Alias::new("TEMP_BAN").into_iden(),
                                        Alias::new("BAN").into_iden(),
                                        Alias::new("SOFTBAN").into_iden(),
                                        Alias::new("JAIL").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sanctionReason"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("sanctionCreatedAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("moderatorUserId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("moderatorTag")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("memberStatement"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("outcome"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"AppealItemOutcome\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("UPHELD").into_iden(),
                                        Alias::new("ARCHIVED").into_iden(),
                                        Alias::new("DELETED").into_iden(),
                                        Alias::new("LOCKED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PENDING"),
                    )
                    .col(ColumnDef::new(Alias::new("outcomeNote")).string().null())
                    .col(ColumnDef::new(Alias::new("decidedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("decidedByUserId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("decidedByTag")).string().null())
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
                            .name("ban_appeal_sanctions_appealId_fkey")
                            .from(Alias::new("ban_appeal_sanctions"), Alias::new("appealId"))
                            .to(Alias::new("ban_appeals"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("ban_appeal_sanctions_sanctionId_fkey")
                            .from(Alias::new("ban_appeal_sanctions"), Alias::new("sanctionId"))
                            .to(Alias::new("sanctions"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("ban_appeal_sanctions_guildId_fkey")
                            .from(Alias::new("ban_appeal_sanctions"), Alias::new("guildId"))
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
                    .name("ban_appeal_sanctions_appealId_idx")
                    .table(Alias::new("ban_appeal_sanctions"))
                    .col(Alias::new("appealId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ban_appeal_sanctions_guildId_outcome_idx")
                    .table(Alias::new("ban_appeal_sanctions"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("outcome"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ban_appeal_sanctions_sanctionId_idx")
                    .table(Alias::new("ban_appeal_sanctions"))
                    .col(Alias::new("sanctionId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("ban_appeal_sanctions"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
