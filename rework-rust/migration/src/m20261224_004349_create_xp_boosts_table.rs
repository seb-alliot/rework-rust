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
                    .table(Alias::new("xp_boosts"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("multiplier")).double().not_null())
                    .col(
                        ColumnDef::new(Alias::new("startsAt"))
                            .date_time()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("endsAt")).date_time().not_null())
                    .col(ColumnDef::new(Alias::new("label")).string().null())
                    .col(ColumnDef::new(Alias::new("userId")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("announceChannelId"))
                            .string()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("startAnnouncedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(
                        ColumnDef::new(Alias::new("endAnnouncedAt"))
                            .date_time()
                            .null(),
                    )
                    .col(ColumnDef::new(Alias::new("createdById")).string().null())
                    .col(
                        ColumnDef::new(Alias::new("createdAt"))
                            .date_time()
                            .not_null()
                            .default(Expr::current_timestamp()),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("xp_boosts_guildId_fkey")
                            .from(Alias::new("xp_boosts"), Alias::new("guildId"))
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
                    .name("xp_boosts_guildId_endsAt_idx")
                    .table(Alias::new("xp_boosts"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("endsAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("xp_boosts_endsAt_idx")
                    .table(Alias::new("xp_boosts"))
                    .col(Alias::new("endsAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(Alias::new("xp_boosts")).to_owned())
            .await?;
        Ok(())
    }
}
