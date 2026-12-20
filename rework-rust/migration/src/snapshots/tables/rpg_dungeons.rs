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
                    .table(Alias::new("rpg_dungeons"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("description")).string().not_null().default(""))
                    .col(ColumnDef::new(Alias::new("emoji")).string().not_null().default("🏰"))
                    .col(ColumnDef::new(Alias::new("level_required")).integer().not_null().default(1))
                    .col(ColumnDef::new(Alias::new("energy_cost")).integer().not_null().default(40))
                    .col(ColumnDef::new(Alias::new("cooldown_hours")).integer().not_null().default(24))
                    .col(ColumnDef::new(Alias::new("boss_names")).json().not_null().default("[]"))
                    .col(ColumnDef::new(Alias::new("completion_coins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("completion_xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("completion_item_name")).string().null())
                    .col(ColumnDef::new(Alias::new("completion_title_id")).string().null())
                    .col(ColumnDef::new(Alias::new("completion_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("first_clear_coins")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("first_clear_xp")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("first_clear_item_name")).string().null())
                    .col(ColumnDef::new(Alias::new("first_clear_title_id")).string().null())
                    .col(ColumnDef::new(Alias::new("first_clear_role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("first_clear_user_id")).string().null())
                    .col(ColumnDef::new(Alias::new("first_clear_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_dungeons_guild_id_guilds_fkey")
                    .from(Alias::new("rpg_dungeons"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_dungeons_completion_title_id_rpg_titles_fkey")
                    .from(Alias::new("rpg_dungeons"), Alias::new("completion_title_id"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_dungeons_first_clear_title_id_rpg_titles_fkey")
                    .from(Alias::new("rpg_dungeons"), Alias::new("first_clear_title_id"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_dungeons_guild_id_name_uniq")
                    .table(Alias::new("rpg_dungeons"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("name"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_dungeons_completion_title_id")
                    .table(Alias::new("rpg_dungeons"))
                    .col(Alias::new("completion_title_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_dungeons_first_clear_title_id")
                    .table(Alias::new("rpg_dungeons"))
                    .col(Alias::new("first_clear_title_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_dungeons"))
                    .name("rpg_dungeons_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_dungeons"))
                    .name("rpg_dungeons_completion_title_id_rpg_titles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_dungeons"))
                    .name("rpg_dungeons_first_clear_title_id_rpg_titles_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_dungeons_guild_id_name_uniq").table(Alias::new("rpg_dungeons")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_dungeons_completion_title_id").table(Alias::new("rpg_dungeons")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_dungeons_first_clear_title_id").table(Alias::new("rpg_dungeons")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_dungeons"))
                .to_owned())
            .await?;
        Ok(())
}
}
