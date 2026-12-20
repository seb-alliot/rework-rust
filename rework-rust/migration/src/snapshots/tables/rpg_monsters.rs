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
                    .table(Alias::new("rpg_monsters"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().not_null())
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null().default("👹"))
                    .col(ColumnDef::new(Alias::new("level")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("health")).integer().not_null().default(50))
                    .col(ColumnDef::new(Alias::new("attack")).integer().not_null().default(8))
                    .col(ColumnDef::new(Alias::new("defense")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("speed")).integer().not_null().default(5))
                    .col(ColumnDef::new(Alias::new("xp_reward")).integer().not_null().default(20))
                    .col(ColumnDef::new(Alias::new("coin_reward")).integer().not_null().default(10))
                    .col(ColumnDef::new(Alias::new("drops")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("is_boss")).boolean().not_null().default(false))
                    .col(ColumnDef::new(Alias::new("boss_respawn_hours")).integer().null())
                    .col(ColumnDef::new(Alias::new("clan_points")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("first_kill_coin_reward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("first_kill_xp_reward")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("first_kill_item_name")).string().null())
                    .col(ColumnDef::new(Alias::new("first_kill_clan_points")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("first_kill_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("first_kill_title_id")).string().null())
                    .col(ColumnDef::new(Alias::new("win_title_id")).string().null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_monsters_first_kill_title_id_rpg_titles_fkey")
                    .from(Alias::new("rpg_monsters"), Alias::new("first_kill_title_id"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_monsters_win_title_id_rpg_titles_fkey")
                    .from(Alias::new("rpg_monsters"), Alias::new("win_title_id"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_monsters_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_monsters"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_monsters_guild_id_name_uniq")
                    .table(Alias::new("rpg_monsters"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_monsters_first_kill_title_id")
                    .table(Alias::new("rpg_monsters"))
                    .col(Alias::new("first_kill_title_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_monsters_win_title_id")
                    .table(Alias::new("rpg_monsters"))
                    .col(Alias::new("win_title_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_monsters"))
                    .name("rpg_monsters_first_kill_title_id_rpg_titles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_monsters"))
                    .name("rpg_monsters_win_title_id_rpg_titles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_monsters"))
                    .name("rpg_monsters_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_monsters_guild_id_name_uniq").table(Alias::new("rpg_monsters")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_monsters_first_kill_title_id").table(Alias::new("rpg_monsters")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_monsters_win_title_id").table(Alias::new("rpg_monsters")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_monsters"))
                .to_owned())
            .await?;
        Ok(())
}
}
