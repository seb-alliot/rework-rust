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
                    .table(Alias::new("clan_bets"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("threadId")).string().null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("shape"))
                            .string()
                            .not_null()
                            .default("DUEL"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("access"))
                            .string()
                            .not_null()
                            .default("TARGETED"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("stakeMode"))
                            .string()
                            .not_null()
                            .default("PER_MEMBER"),
                    )
                    .col(ColumnDef::new(Alias::new("subject")).string().not_null())
                    .col(ColumnDef::new(Alias::new("stake")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("season"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(
                        ColumnDef::new(Alias::new("status"))
                            .string()
                            .not_null()
                            .default("PENDING"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("expiresAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("winningSideId")).string().null())
                    .col(ColumnDef::new(Alias::new("resolvedById")).string().null())
                    .col(ColumnDef::new(Alias::new("resolvedAt")).date_time().null())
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
                            .name("clan_bets_guildId_fkey")
                            .from(Alias::new("clan_bets"), Alias::new("guildId"))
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
                    .name("clan_bets_guildId_status_expiresAt_idx")
                    .table(Alias::new("clan_bets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("status"))
                    .col(Alias::new("expiresAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_bets_guildId_season_status_idx")
                    .table(Alias::new("clan_bets"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("season"))
                    .col(Alias::new("status"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("clan_bets")).to_owned())
            .await?;
        Ok(())
    }
}
