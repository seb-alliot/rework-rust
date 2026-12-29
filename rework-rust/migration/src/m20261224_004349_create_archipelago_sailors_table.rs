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
                    .table(Alias::new("archipelago_sailors"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("seaId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("position")).string().not_null())
                    .col(ColumnDef::new(Alias::new("supplies")).integer().not_null())
                    .col(
                        ColumnDef::new(Alias::new("suppliesAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("cargo"))
                            .array(ColumnType::Text)
                            .null()
                            .default("{}"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("fragments"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("renown"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("visits"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(
                        ColumnDef::new(Alias::new("ship"))
                            .json()
                            .not_null()
                            .default(runique_cli::migration::runtime::text_default(manager, "{}")),
                    )
                    .col(ColumnDef::new(Alias::new("encounter")).string().null())
                    .col(ColumnDef::new(Alias::new("sosAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("sosOpen"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("photoDay")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("riddleFound"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(
                        ColumnDef::new(Alias::new("bonusPaid"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("version"))
                            .integer()
                            .not_null()
                            .default(0),
                    )
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("lastActionAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("archipelago_sailors_seaId_fkey")
                            .from(Alias::new("archipelago_sailors"), Alias::new("seaId"))
                            .to(Alias::new("archipelago_seas"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("archipelago_sailors_seaId_userId_key")
                    .table(Alias::new("archipelago_sailors"))
                    .col(Alias::new("seaId"))
                    .col(Alias::new("userId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("archipelago_sailors_seaId_renown_idx")
                    .table(Alias::new("archipelago_sailors"))
                    .col(Alias::new("seaId"))
                    .col(Alias::new("renown"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("archipelago_sailors_guildId_userId_idx")
                    .table(Alias::new("archipelago_sailors"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("archipelago_sailors"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
