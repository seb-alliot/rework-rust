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
                    .table(Alias::new("archipelago_seas"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("number")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("seed")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("size")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("theme"))
                            .string()
                            .not_null()
                            .default("SUNNY"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("discovered"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("lit"))
                            .array(ColumnType::Integer)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("looted"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("krakenHits"))
                            .array(ColumnType::Integer)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("townGifts"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(ColumnDef::new(Alias::new("whalePhotoDay")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("milestone"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("startedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(ColumnDef::new(Alias::new("completedAt")).date_time().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("archipelago_seas_guildId_fkey")
                            .from(Alias::new("archipelago_seas"), Alias::new("guildId"))
                            .to(Alias::new("guilds"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("archipelago_seas_guildId_number_key")
                    .table(Alias::new("archipelago_seas"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("number"))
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
                    .table(Alias::new("archipelago_seas"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
