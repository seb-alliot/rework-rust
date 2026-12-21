// runique: column lengths recorded
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("starboard_entries"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("authorId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("starMessageId")).string().null())
                    .col(ColumnDef::new(Alias::new("starChannelId")).string().null())
                    .col(ColumnDef::new(Alias::new("upvotes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("downvotes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("peakScore")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("excerpt")).string().null())
                    .col(ColumnDef::new(Alias::new("imageUrl")).string().null())
                    .col(ColumnDef::new(Alias::new("postedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("blockedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("blockedById")).string().null())
                    .col(ColumnDef::new(Alias::new("rewardedAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("xpGranted")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("coinsGranted")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("starboard_entries_guildId_fkey")
                    .from(Alias::new("starboard_entries"), Alias::new("guildId"))
                    .to(Alias::new("starboard_configs"), Alias::new("guildId"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("starboard_entries_guildId_messageId_key")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("messageId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("starboard_entries_guildId_score_idx")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("score"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("starboard_entries_guildId_createdAt_idx")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("starboard_entries_guildId_peakScore_idx")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("peakScore"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("starboard_entries_starMessageId_idx")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("starMessageId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("starboard_entries_authorId_idx")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("authorId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("starboard_entries_guildId_authorId_idx")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("authorId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("starboard_entries"))
                    .name("starboard_entries_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("starboard_entries_guildId_messageId_key").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("starboard_entries_guildId_score_idx").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("starboard_entries_guildId_createdAt_idx").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("starboard_entries_guildId_peakScore_idx").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("starboard_entries_starMessageId_idx").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("starboard_entries_authorId_idx").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("starboard_entries_guildId_authorId_idx").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("starboard_entries"))
                .to_owned())
            .await?;
        Ok(())
}
}
