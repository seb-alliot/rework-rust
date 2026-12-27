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
                    .table(Alias::new("welcome_experiment_assignments"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("experimentId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("variantKey")).string().not_null())
                    .col(ColumnDef::new(Alias::new("assignedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("welcome_experiment_assignments_experimentId_fkey")
                    .from(Alias::new("welcome_experiment_assignments"), Alias::new("experimentId"))
                    .to(Alias::new("welcome_experiments"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("welcome_experiment_assignments_experimentId_userId_key")
                    .table(Alias::new("welcome_experiment_assignments"))
                    .col(Alias::new("experimentId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("welcome_experiment_assignments_experimentId_variantKey_idx")
                    .table(Alias::new("welcome_experiment_assignments"))
                    .col(Alias::new("experimentId"))
                    .col(Alias::new("variantKey"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("welcome_experiment_assignments_guildId_idx")
                    .table(Alias::new("welcome_experiment_assignments"))
                    .col(Alias::new("guildId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("welcome_experiment_assignments"))
                    .name("welcome_experiment_assignments_experimentId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("welcome_experiment_assignments_experimentId_userId_key").table(Alias::new("welcome_experiment_assignments")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("welcome_experiment_assignments_experimentId_variantKey_idx").table(Alias::new("welcome_experiment_assignments")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("welcome_experiment_assignments_guildId_idx").table(Alias::new("welcome_experiment_assignments")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("welcome_experiment_assignments"))
                .to_owned())
            .await?;
        Ok(())
}
}
