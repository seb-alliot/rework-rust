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
                    .table(Alias::new("ranked_tier_roles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("tier_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("role_id")).string().not_null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ranked_tier_roles_guild_id_guilds_fkey")
                    .from(Alias::new("ranked_tier_roles"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ranked_tier_roles_guild_id_tier_key_uniq")
                    .table(Alias::new("ranked_tier_roles"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("tier_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ranked_tier_roles"))
                    .name("ranked_tier_roles_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("ranked_tier_roles_guild_id_tier_key_uniq").table(Alias::new("ranked_tier_roles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ranked_tier_roles"))
                .to_owned())
            .await?;
        Ok(())
}
}
