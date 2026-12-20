// runique: from none
use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(Alias::new("guild_network_members"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("network_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("role"))
                            .string()
                            .not_null()
                            .default("MEMBER"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("added_by_id"))
                            .string()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("added_at"))
                            .timestamp_with_time_zone()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("guild_network_members_network_id_guild_networks_fkey")
                            .from(
                                Alias::new("guild_network_members"),
                                Alias::new("network_id"),
                            )
                            .to(Alias::new("guild_networks"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("guild_network_members_guild_id_guilds_fkey")
                            .from(Alias::new("guild_network_members"), Alias::new("guild_id"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_network_members_network_id_guild_id_uniq")
                    .table(Alias::new("guild_network_members"))
                    .col(Alias::new("network_id"))
                    .col(Alias::new("guild_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_guild_network_members_guild_id")
                    .table(Alias::new("guild_network_members"))
                    .col(Alias::new("guild_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("guild_network_members"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
