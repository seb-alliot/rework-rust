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
                    .table(Alias::new("reputation_tiers"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("threshold")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("roleId")).string().not_null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("reputation_tiers_guildId_fkey")
                            .from(Alias::new("reputation_tiers"), Alias::new("guildId"))
                            .to(Alias::new("reputation_configs"), Alias::new("guildId"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("reputation_tiers_guildId_threshold_key")
                    .table(Alias::new("reputation_tiers"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("threshold"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("reputation_tiers_guildId_roleId_key")
                    .table(Alias::new("reputation_tiers"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("roleId"))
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
                    .table(Alias::new("reputation_tiers"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
