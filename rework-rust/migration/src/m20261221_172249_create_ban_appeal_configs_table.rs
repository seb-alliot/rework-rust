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
                        ColumnDef::new(Alias::new("guildId"))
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
                    .col(ColumnDef::new(Alias::new("formId")).string().null())
                    .col(ColumnDef::new(Alias::new("staffChannelId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("inviteChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("cooldownDays"))
                            .integer()
                            .not_null()
                            .default(30),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("appealableTypes"),
                            ColumnType::Array(sea_query::RcOrArc::new(ColumnType::Enum {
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
                            })),
                        )
                        .null()
                        .default("{\"BAN\"}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("maxSanctionsPerAppeal"))
                            .integer()
                            .not_null()
                            .default(3),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealWindowDays"))
                            .integer()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("cooldownByType")).json().null())
                    .col(ColumnDef::new(Alias::new("formIdByType")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("notifyOnSanctionDM"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("excludeIssuingModerator"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("notifyIssuingModerator"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealVerification"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealSaveIp"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appealSaveDevice"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("appealVerificationLevel"),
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
                    .col(
                        ColumnDef::new(Alias::new("notifyOnBanDM"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("welcomeText")).string().null())
                    .col(ColumnDef::new(Alias::new("acceptMessage")).string().null())
                    .col(ColumnDef::new(Alias::new("denyMessage")).string().null())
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
                            .name("ban_appeal_configs_formId_fkey")
                            .from(Alias::new("ban_appeal_configs"), Alias::new("formId"))
                            .to(Alias::new("custom_forms"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::SetNull)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("ban_appeal_configs_guildId_fkey")
                            .from(Alias::new("ban_appeal_configs"), Alias::new("guildId"))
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
                    .name("idx_ban_appeal_configs_formId")
                    .table(Alias::new("ban_appeal_configs"))
                    .col(Alias::new("formId"))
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
