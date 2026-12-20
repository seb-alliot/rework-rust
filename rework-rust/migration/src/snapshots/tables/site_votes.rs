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
                    .table(Alias::new("site_votes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("vote_site_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("window")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null())
                    .col(ColumnDef::new(Alias::new("coins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("site_votes_vote_site_id_site_vote_sites_fkey")
                    .from(Alias::new("site_votes"), Alias::new("vote_site_id"))
                    .to(Alias::new("site_vote_sites"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("site_votes_vote_site_id_user_id_window_uniq")
                    .table(Alias::new("site_votes"))
                    .col(Alias::new("vote_site_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("window"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_votes_guild_id_created_at")
                    .table(Alias::new("site_votes"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_site_votes_guild_id_user_id_created_at")
                    .table(Alias::new("site_votes"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("site_votes"))
                    .name("site_votes_vote_site_id_site_vote_sites_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("site_votes_vote_site_id_user_id_window_uniq").table(Alias::new("site_votes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_site_votes_guild_id_created_at").table(Alias::new("site_votes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_site_votes_guild_id_user_id_created_at").table(Alias::new("site_votes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("site_votes"))
                .to_owned())
            .await?;
        Ok(())
}
}
