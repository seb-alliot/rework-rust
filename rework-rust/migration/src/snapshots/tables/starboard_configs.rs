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
                    .table(Alias::new("starboard_configs"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("channelId")).string().null())
                    .col(ColumnDef::new(Alias::new("upvoteEmojis")).array(ColumnType::Text).null().default("{\"👍\"}"))
                    .col(ColumnDef::new(Alias::new("downvoteEmojis")).array(ColumnType::Text).null().default("{\"👎\"}"))
                    .col(ColumnDef::new(Alias::new("threshold")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("countEmbedReactions")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("autoReactEmbed")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("autoReactChannels")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("watchedChannels")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("ignoredChannels")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("allowBots")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("ignoreAuthorVotes")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("embedColor")).string().not_null().default("#F5C518"))
                    .col(ColumnDef::new(Alias::new("removeBelowThreshold")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("maxMessageAgeDays")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("channelThresholds")).json().not_null().default("{}"))
                    .col(ColumnDef::new(Alias::new("blockedUserIds")).array(ColumnType::Text).null().default("{}"))
                    .col(ColumnDef::new(Alias::new("rewardXp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("rewardCoins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tiers")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("notifyAuthor")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("starboard_configs_guildId_fkey")
                    .from(Alias::new("starboard_configs"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("starboard_configs"))
                    .name("starboard_configs_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("starboard_configs"))
                .to_owned())
            .await?;
        Ok(())
}
}
