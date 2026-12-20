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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("author_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("star_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("star_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("upvotes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("downvotes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("peak_score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("excerpt")).string().null())
                    .col(ColumnDef::new(Alias::new("image_url")).string().null())
                    .col(ColumnDef::new(Alias::new("posted_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("blocked_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("blocked_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("rewarded_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("xp_granted")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("coins_granted")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("config_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("starboard_entries_config_id_starboard_configs_fkey")
                    .from(Alias::new("starboard_entries"), Alias::new("config_id"))
                    .to(Alias::new("starboard_configs"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("starboard_entries_guild_id_message_id_uniq")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("message_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_starboard_entries_guild_id_score")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("score"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_starboard_entries_guild_id_created_at")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_starboard_entries_guild_id_peak_score")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("peak_score"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_starboard_entries_star_message_id")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("star_message_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_starboard_entries_author_id")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("author_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_starboard_entries_guild_id_author_id")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("author_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_starboard_entries_config_id")
                    .table(Alias::new("starboard_entries"))
                    .col(Alias::new("config_id"))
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
                    .name("starboard_entries_config_id_starboard_configs_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("starboard_entries_guild_id_message_id_uniq").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_starboard_entries_guild_id_score").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_starboard_entries_guild_id_created_at").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_starboard_entries_guild_id_peak_score").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_starboard_entries_star_message_id").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_starboard_entries_author_id").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_starboard_entries_guild_id_author_id").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_starboard_entries_config_id").table(Alias::new("starboard_entries")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("starboard_entries"))
                .to_owned())
            .await?;
        Ok(())
}
}
