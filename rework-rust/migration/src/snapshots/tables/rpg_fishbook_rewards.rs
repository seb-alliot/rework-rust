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
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("tier")).string().not_null())
                    .col(ColumnDef::new(Alias::new("coinReward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("xpReward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("clanPoints")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("itemName")).string().null())
                    .col(ColumnDef::new(Alias::new("roleId")).string().null())
                    .col(ColumnDef::new(Alias::new("titleId")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updatedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_fishbook_rewards_guildId_fkey")
                    .from(Alias::new("rpg_fishbook_rewards"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_fishbook_rewards_titleId_fkey")
                    .from(Alias::new("rpg_fishbook_rewards"), Alias::new("titleId"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_fishbook_rewards_guildId_tier_key")
                    .table(Alias::new("rpg_fishbook_rewards"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("tier"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_fishbook_rewards_titleId")
                    .table(Alias::new("rpg_fishbook_rewards"))
                    .col(Alias::new("titleId"))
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
                    .name("rpg_fishbook_rewards_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_fishbook_rewards"))
                    .name("rpg_fishbook_rewards_titleId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_fishbook_rewards_guildId_tier_key").table(Alias::new("rpg_fishbook_rewards")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_fishbook_rewards_titleId").table(Alias::new("rpg_fishbook_rewards")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_fishbook_rewards"))
                .to_owned())
            .await?;
        Ok(())
}
}
