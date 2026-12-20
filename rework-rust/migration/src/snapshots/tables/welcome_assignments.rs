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
                    .table(Alias::new("welcome_assignments"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("experiment_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("variant_key")).string().not_null())
                    .col(ColumnDef::new(Alias::new("assigned_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("welcome_assignments_experiment_id_welcome_experiments_fkey")
                    .from(Alias::new("welcome_assignments"), Alias::new("experiment_id"))
                    .to(Alias::new("welcome_experiments"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("welcome_assignments_experiment_id_user_id_uniq")
                    .table(Alias::new("welcome_assignments"))
                    .col(Alias::new("experiment_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_welcome_assignments_experiment_id_variant_key")
                    .table(Alias::new("welcome_assignments"))
                    .col(Alias::new("experiment_id"))
                    .col(Alias::new("variant_key"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("welcome_assignments"))
                    .name("welcome_assignments_experiment_id_welcome_experiments_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("welcome_assignments_experiment_id_user_id_uniq").table(Alias::new("welcome_assignments")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_welcome_assignments_experiment_id_variant_key").table(Alias::new("welcome_assignments")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("welcome_assignments"))
                .to_owned())
            .await?;
        Ok(())
}
}
