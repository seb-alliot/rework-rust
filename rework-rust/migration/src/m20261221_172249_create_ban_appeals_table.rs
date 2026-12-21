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
                    .table(Alias::new("ban_appeals"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userTag")).string().null())
                    .col(ColumnDef::new(Alias::new("avatar")).string().null())
                    .col(ColumnDef::new(Alias::new("data")).json().not_null())
                    .col(ColumnDef::new(Alias::new("formId")).string().null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("status"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"BanAppealStatus\"").into_iden(),
                                    variants: vec![
                                        Alias::new("PENDING").into_iden(),
                                        Alias::new("NEEDS_INFO").into_iden(),
                                        Alias::new("ACCEPTED").into_iden(),
                                        Alias::new("DENIED").into_iden(),
                                        Alias::new("DENIED_PERMANENT").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("PENDING"),
                    )
                    .col(ColumnDef::new(Alias::new("banReason")).string().null())
                    .col(ColumnDef::new(Alias::new("staffChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("staffMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("infoRequest")).string().null())
                    .col(ColumnDef::new(Alias::new("infoResponse")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("infoRequestedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("messages"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("decidedByUserId"))
                            .string()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("decidedByTag")).string().null())
                    .col(ColumnDef::new(Alias::new("decisionReason")).string().null())
                    .col(ColumnDef::new(Alias::new("decidedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("dmDelivered"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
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
                            .name("ban_appeals_guildId_fkey")
                            .from(Alias::new("ban_appeals"), Alias::new("guildId"))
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
                    .name("ban_appeals_guildId_status_idx")
                    .table(Alias::new("ban_appeals"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ban_appeals_guildId_userId_idx")
                    .table(Alias::new("ban_appeals"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("ban_appeals")).to_owned())
            .await?;
        Ok(())
    }
}
