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
                    .table(Alias::new("rpg_fish_catches"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("fish_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("fish_emoji")).string().not_null())
                    .col(ColumnDef::new(Alias::new("rarity")).string().not_null())
                    .col(ColumnDef::new(Alias::new("value")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("profile_id")).string().not_null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_fish_catches_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_fish_catches"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_fish_catches_profile_id_rpg_profiles_fkey")
                    .from(Alias::new("rpg_fish_catches"), Alias::new("profile_id"))
                    .to(Alias::new("rpg_profiles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_fish_catches_guild_id_user_id")
                    .table(Alias::new("rpg_fish_catches"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_fish_catches_guild_id_created_at")
                    .table(Alias::new("rpg_fish_catches"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_fish_catches_profile_id")
                    .table(Alias::new("rpg_fish_catches"))
                    .col(Alias::new("profile_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_fish_catches"))
                    .name("rpg_fish_catches_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_fish_catches"))
                    .name("rpg_fish_catches_profile_id_rpg_profiles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_fish_catches_guild_id_user_id").table(Alias::new("rpg_fish_catches")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_fish_catches_guild_id_created_at").table(Alias::new("rpg_fish_catches")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_fish_catches_profile_id").table(Alias::new("rpg_fish_catches")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_fish_catches"))
                .to_owned())
            .await?;
        Ok(())
}
}
