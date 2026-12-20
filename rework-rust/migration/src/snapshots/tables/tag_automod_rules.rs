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
                    .table(Alias::new("tag_automod_rules"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("enabled")).boolean().not_null().default(true))
                    .col(ColumnDef::new(Alias::new("effect")).string().not_null().default("BLOCK"))
                    .col(ColumnDef::new(Alias::new("target_type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("target_guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("target_name")).string().null())
                    .col(ColumnDef::new(Alias::new("target_icon")).string().null())
                    .col(ColumnDef::new(Alias::new("pattern")).string().null())
                    .col(ColumnDef::new(Alias::new("match_mode")).string().not_null().default("EXACT"))
                    .col(ColumnDef::new(Alias::new("action")).string().not_null().default("ALERT"))
                    .col(ColumnDef::new(Alias::new("duration_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("role_id")).string().null())
                    .col(ColumnDef::new(Alias::new("message")).string().null())
                    .col(ColumnDef::new(Alias::new("escalate_after_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("escalate_action")).string().null())
                    .col(ColumnDef::new(Alias::new("escalate_duration_min")).integer().null())
                    .col(ColumnDef::new(Alias::new("expires_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("MANUAL"))
                    .col(ColumnDef::new(Alias::new("created_by")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tag_automod_rules_guild_id")
                    .table(Alias::new("tag_automod_rules"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_tag_automod_rules_target_guild_id")
                    .table(Alias::new("tag_automod_rules"))
                    .col(Alias::new("target_guild_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_index(Index::drop().name("idx_tag_automod_rules_guild_id").table(Alias::new("tag_automod_rules")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_tag_automod_rules_target_guild_id").table(Alias::new("tag_automod_rules")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("tag_automod_rules"))
                .to_owned())
            .await?;
        Ok(())
}
}
