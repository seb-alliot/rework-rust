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
                    .table(Alias::new("ranked_members"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("rp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("peak_rp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tier_key")).string().not_null().default("BRONZE_1"))
                    .col(ColumnDef::new(Alias::new("previous_tier_key")).string().null())
                    .col(ColumnDef::new(Alias::new("peak_tier_key")).string().null())
                    .col(ColumnDef::new(Alias::new("streak_days")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("best_streak")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_active_date")).string().null())
                    .col(ColumnDef::new(Alias::new("streak_freezes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("daily_rp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("daily_rp_date")).string().null())
                    .col(ColumnDef::new(Alias::new("daily_reactions")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_decay_date")).string().null())
                    .col(ColumnDef::new(Alias::new("total_rp_earned")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("global_opt_out")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ranked_members_guild_id_guilds_fkey")
                    .from(Alias::new("ranked_members"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ranked_members_guild_id_user_id_uniq")
                    .table(Alias::new("ranked_members"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_ranked_members_guild_id_rp")
                    .table(Alias::new("ranked_members"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("rp"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_ranked_members_guild_id_streak_days")
                    .table(Alias::new("ranked_members"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("streak_days"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_ranked_members_user_id")
                    .table(Alias::new("ranked_members"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ranked_members"))
                    .name("ranked_members_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("ranked_members_guild_id_user_id_uniq").table(Alias::new("ranked_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_ranked_members_guild_id_rp").table(Alias::new("ranked_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_ranked_members_guild_id_streak_days").table(Alias::new("ranked_members")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_ranked_members_user_id").table(Alias::new("ranked_members")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ranked_members"))
                .to_owned())
            .await?;
        Ok(())
}
}
