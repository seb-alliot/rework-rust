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
                    .table(Alias::new("season_baselines"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("seasonId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("xp")).integer().not_null())
                    .primary_key(
                        Index::create()
                            .col(Alias::new("seasonId"))
                            .col(Alias::new("userId")),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("season_baselines_seasonId_fkey")
                            .from(Alias::new("season_baselines"), Alias::new("seasonId"))
                            .to(Alias::new("leveling_seasons"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("season_baselines"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
