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
                    .table(Alias::new("clan_bet_sides"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("bet_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("position")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("label")).string().not_null())
                    .col(ColumnDef::new(Alias::new("capacity")).integer().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("clan_bet_sides_bet_id_clan_bets_fkey")
                            .from(Alias::new("clan_bet_sides"), Alias::new("bet_id"))
                            .to(Alias::new("clan_bets"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::NoAction),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("clan_bet_sides_bet_id_position_uniq")
                    .table(Alias::new("clan_bet_sides"))
                    .col(Alias::new("bet_id"))
                    .col(Alias::new("position"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("clan_bet_sides")).to_owned())
            .await?;
        Ok(())
    }
}
