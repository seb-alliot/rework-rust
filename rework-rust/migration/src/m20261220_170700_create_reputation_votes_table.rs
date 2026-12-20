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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("giver_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("receiver_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new_with_type(
                            Alias::new("kind"),
                            if manager.get_connection().get_database_backend()
                                == sea_orm::DbBackend::Postgres
                            {
                                ColumnType::Enum {
                                    name: Alias::new("ReputationVoteKind").into_iden(),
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
                        ColumnDef::new(Alias::new("xp_granted"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("coins_granted"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("reaction_emoji")).string().null())
                    .col(ColumnDef::new(Alias::new("day")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("created_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("reputation_votes_guild_id_guilds_fkey")
                            .from(Alias::new("reputation_votes"), Alias::new("guild_id"))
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
                    .name("idx_reputation_votes_guild_id_giver_id_receiver_id_created_at")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("giver_id"))
                    .col(Alias::new("receiver_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_reputation_votes_guild_id_receiver_id")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("receiver_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_reputation_votes_guild_id_giver_id_day")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("giver_id"))
                    .col(Alias::new("day"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_reputation_votes_receiver_id")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("receiver_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_reputation_votes_guild_id_created_at")
                    .table(Alias::new("reputation_votes"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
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
