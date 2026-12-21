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
                    .table(Alias::new("notifications"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("kind"))
                            .string()
                            .not_null()
                            .default("system.generic"),
                    )
                    .col(
                        ColumnDef::new(Alias::new("category"))
                            .string()
                            .not_null()
                            .default("system"),
                    )
                    .col(ColumnDef::new(Alias::new("title")).string().not_null())
                    .col(ColumnDef::new(Alias::new("message")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("type"))
                            .string()
                            .not_null()
                            .default("INFO"),
                    )
                    .col(ColumnDef::new(Alias::new("link")).string().null())
                    .col(ColumnDef::new(Alias::new("actorId")).string().null())
                    .col(ColumnDef::new(Alias::new("groupKey")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("count"))
                            .integer()
                            .not_null()
                            .default(1),
                    )
                    .col(ColumnDef::new(Alias::new("data")).json().null())
                    .col(
                        ColumnDef::new(Alias::new("isRead"))
                            .boolean()
                            .not_null()
                            .default(false),
                    )
                    .col(ColumnDef::new(Alias::new("archivedAt")).date_time().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .col(
                        ColumnDef::new(Alias::new("updatedAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("notifications_guildId_fkey")
                            .from(Alias::new("notifications"), Alias::new("guildId"))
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
                    .name("notifications_guildId_userId_isRead_idx")
                    .table(Alias::new("notifications"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("isRead"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("notifications_userId_archivedAt_updatedAt_idx")
                    .table(Alias::new("notifications"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("archivedAt"))
                    .col(Alias::new("updatedAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("notifications_guildId_userId_groupKey_idx")
                    .table(Alias::new("notifications"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("userId"))
                    .col(Alias::new("groupKey"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("notifications")).to_owned())
            .await?;
        Ok(())
    }
}
