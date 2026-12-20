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
                    .table(Alias::new("rpg_fishbook_rewards"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("tier")).string().not_null())
                    .col(ColumnDef::new(Alias::new("coin_reward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("xp_reward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("clan_points")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("item_name")).string().null())
                    .col(ColumnDef::new(Alias::new("role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("title_id")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_fishbook_rewards_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_fishbook_rewards"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_fishbook_rewards_title_id_rpg_titles_fkey")
                    .from(Alias::new("rpg_fishbook_rewards"), Alias::new("title_id"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_fishbook_rewards_guild_id_tier_uniq")
                    .table(Alias::new("rpg_fishbook_rewards"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("tier"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_fishbook_rewards_title_id")
                    .table(Alias::new("rpg_fishbook_rewards"))
                    .col(Alias::new("title_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_fishbook_rewards"))
                    .name("rpg_fishbook_rewards_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_fishbook_rewards"))
                    .name("rpg_fishbook_rewards_title_id_rpg_titles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_fishbook_rewards_guild_id_tier_uniq").table(Alias::new("rpg_fishbook_rewards")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_fishbook_rewards_title_id").table(Alias::new("rpg_fishbook_rewards")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_fishbook_rewards"))
                .to_owned())
            .await?;
        Ok(())
}
}
