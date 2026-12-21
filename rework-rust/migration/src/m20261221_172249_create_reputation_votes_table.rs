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
                    .table(Alias::new("reputation_votes"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("giverId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("receiverId")).string().not_null())
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("\"ReputationVoteKind\"").into_iden(),
                                    variants: vec![
                                        Alias::new("VOTE").into_iden(),
                                        Alias::new("ADJUSTMENT").into_iden(),
                                    ],
                                }
                            } else {
                                ColumnType::String(Default::default())
                            },
                        )
                        .not_null()
                        .default("VOTE"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("value"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("xpGranted"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("coinsGranted"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().null())
                    .col(ColumnDef::new(Alias::new("reactionEmoji")).string().null())
                    .col(ColumnDef::new(Alias::new("day")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("reputation_votes_guildId_fkey")
                            .from(Alias::new("reputation_votes"), Alias::new("guildId"))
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
                    .name("reputation_votes_guildId_giverId_receiverId_createdAt_idx")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("giverId"))
                    .col(Alias::new("receiverId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("reputation_votes_guildId_receiverId_idx")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("receiverId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("reputation_votes_guildId_giverId_day_idx")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("giverId"))
                    .col(Alias::new("day"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("reputation_votes_receiverId_idx")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("receiverId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("reputation_votes_guildId_createdAt_idx")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("reputation_votes"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
