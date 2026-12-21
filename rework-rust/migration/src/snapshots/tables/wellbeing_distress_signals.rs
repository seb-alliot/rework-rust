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
                    .table(Alias::new("wellbeing_distress_signals"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("userId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channelId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("messageId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("handledAt")).date_time().null())
                    .col(ColumnDef::new(Alias::new("handledById")).string().null())
                    .col(ColumnDef::new(Alias::new("handledByName")).string().null())
                    .col(ColumnDef::new(Alias::new("outcome")).string().null())
                    .col(ColumnDef::new(Alias::new("caseId")).string().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("wellbeing_distress_signals_guildId_fkey")
                    .from(Alias::new("wellbeing_distress_signals"), Alias::new("guildId"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wellbeing_distress_signals_guildId_handledAt_idx")
                    .table(Alias::new("wellbeing_distress_signals"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("handledAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("wellbeing_distress_signals_createdAt_idx")
                    .table(Alias::new("wellbeing_distress_signals"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("wellbeing_distress_signals"))
                    .name("wellbeing_distress_signals_guildId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("wellbeing_distress_signals_guildId_handledAt_idx").table(Alias::new("wellbeing_distress_signals")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("wellbeing_distress_signals_createdAt_idx").table(Alias::new("wellbeing_distress_signals")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("wellbeing_distress_signals"))
                .to_owned())
            .await?;
        Ok(())
}
}
