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
                    .table(Alias::new("tournament_match_slots"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("tournament_id"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("phase")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("stage")).string().not_null())
                    .col(ColumnDef::new(Alias::new("round")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("starts_at"))
                            .timestamp_with_time_zone()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("place"))
                            .string()
                            .not_null()
                            .default(""),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("tournament_match_slots_tournament_id_tournaments_fkey")
                            .from(
                                Alias::new("tournament_match_slots"),
                                Alias::new("tournament_id"),
                            )
                            .to(Alias::new("tournaments"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("tournament_match_slots_key")
                    .table(Alias::new("tournament_match_slots"))
                    .col(Alias::new("tournament_id"))
                    .col(Alias::new("phase"))
                    .col(Alias::new("stage"))
                    .col(Alias::new("round"))
                    .col(Alias::new("position"))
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
                    .table(Alias::new("tournament_match_slots"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
