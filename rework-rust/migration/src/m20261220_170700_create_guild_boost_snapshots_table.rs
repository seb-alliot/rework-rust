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
                    .table(Alias::new("guild_boost_snapshots"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("date_key")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("boost_count"))
                            .integer()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("booster_count"))
                            .integer()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("tier")).integer().not_null())
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("guild_boost_snapshots_guild_id_date_key_uniq")
                    .table(Alias::new("guild_boost_snapshots"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("date_key"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("guild_boost_snapshots"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
