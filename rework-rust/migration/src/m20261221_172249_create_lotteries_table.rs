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
                    .table(Alias::new("lotteries"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("description"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("requestChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("wheelAnimation"))
                            .boolean()
                            .not_null()
                            .default(true),
                    )
                    .col(
                        ColumnDef::new(Alias::new("appearance"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("DRAFT"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("offers"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("prizes"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "[]")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("maxTicketsPerMember"))
                            .integer()
                            .not_null()
                            .default(10),
                    )
                    .col(ColumnDef::new(Alias::new("maxTickets")).integer().null())
                    .col(
                        ColumnDef::new(Alias::new("requiredRoleIds"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("ticketCount"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("endsAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("openedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("drawnAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("cancelledAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("createdBy")).string().null())
                    .col(ColumnDef::new(Alias::new("discordEventId")).string().null())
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
                            .name("lotteries_guildId_fkey")
                            .from(Alias::new("lotteries"), Alias::new("guildId"))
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
                    .name("lotteries_guildId_createdAt_idx")
                    .table(Alias::new("lotteries"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("lotteries_status_endsAt_idx")
                    .table(Alias::new("lotteries"))
                    .col(Alias::new("status"))
                    .col(Alias::new("endsAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("lotteries")).to_owned())
            .await?;
        Ok(())
    }
}
