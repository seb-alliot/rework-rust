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
                    .table(Alias::new("member_levels"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_xp_gain")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("daily_xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("daily_xp_date")).string().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("member_levels_guild_id_guilds_fkey")
                    .from(Alias::new("member_levels"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("member_levels_guild_id_user_id_uniq")
                    .table(Alias::new("member_levels"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_levels_guild_id_xp")
                    .table(Alias::new("member_levels"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("xp"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_member_levels_user_id")
                    .table(Alias::new("member_levels"))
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
                    .table(Alias::new("member_levels"))
                    .name("member_levels_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("member_levels_guild_id_user_id_uniq").table(Alias::new("member_levels")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_levels_guild_id_xp").table(Alias::new("member_levels")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_member_levels_user_id").table(Alias::new("member_levels")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("member_levels"))
                .to_owned())
            .await?;
        Ok(())
}
}
