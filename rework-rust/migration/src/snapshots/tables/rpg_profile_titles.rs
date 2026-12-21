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
                    .table(Alias::new("rpg_profile_titles"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("profileId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("titleId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("obtainedAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profile_titles_profileId_fkey")
                    .from(Alias::new("rpg_profile_titles"), Alias::new("profileId"))
                    .to(Alias::new("rpg_profiles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("rpg_profile_titles_titleId_fkey")
                    .from(Alias::new("rpg_profile_titles"), Alias::new("titleId"))
                    .to(Alias::new("rpg_titles"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("rpg_profile_titles_profileId_titleId_key")
                    .table(Alias::new("rpg_profile_titles"))
                    .col(Alias::new("profileId"))
                    .col(Alias::new("titleId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_rpg_profile_titles_titleId")
                    .table(Alias::new("rpg_profile_titles"))
                    .col(Alias::new("titleId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profile_titles"))
                    .name("rpg_profile_titles_profileId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("rpg_profile_titles"))
                    .name("rpg_profile_titles_titleId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("rpg_profile_titles_profileId_titleId_key").table(Alias::new("rpg_profile_titles")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_rpg_profile_titles_titleId").table(Alias::new("rpg_profile_titles")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("rpg_profile_titles"))
                .to_owned())
            .await?;
        Ok(())
}
}
