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
                    .table(Alias::new("security_verifications"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("token"))
                            .string()
                            .not_null()
                            .unique_key(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"VerificationStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("VERIFIED").into_iden(),
                                        Alias::new("FLAGGED").into_iden(),
                                        Alias::new("EXPIRED").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PENDING"),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("level"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"VerificationLevel\"").into_iden(),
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
                    .col(ColumnDef::new(Alias::new("appealId")).string().null())
                    .col(ColumnDef::new(Alias::new("ipAddress")).string().null())
                    .col(ColumnDef::new(Alias::new("deviceInfo")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("verifiedDiscordId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("verifiedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("email")).string().null())
                    .col(ColumnDef::new(Alias::new("connections")).json().null())
                    .col(ColumnDef::new(Alias::new("guilds")).json().null())
                    .col(ColumnDef::new(Alias::new("userFetched")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("duplicateDetected"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("duplicateUserId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("duplicateEvidence"))
                            .json()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("fallbackChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("fallbackKind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"VerificationFallbackKind\"").into_iden(),
                                    variants: vec![
                                        Alias::new("THREAD").into_iden(),
                                        Alias::new("TICKET").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("expiresAt"))
                            .date_time()
                            .not_null(),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("security_verifications_guildId_fkey")
                            .from(Alias::new("security_verifications"), Alias::new("guildId"))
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
                    .name("security_verifications_guildId_userId_idx")
                    .table(Alias::new("security_verifications"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("security_verifications_token_idx")
                    .table(Alias::new("security_verifications"))
                    .col(Alias::new("token"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("security_verifications_guildId_status_idx")
                    .table(Alias::new("security_verifications"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("security_verifications_expiresAt_idx")
                    .table(Alias::new("security_verifications"))
                    .col(Alias::new("expiresAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("security_verifications_appealId_idx")
                    .table(Alias::new("security_verifications"))
                    .col(Alias::new("appealId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("security_verifications"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
