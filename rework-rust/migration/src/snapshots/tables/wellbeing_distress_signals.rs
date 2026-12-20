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
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("channel_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("message_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("handled_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("handled_by_id")).string().null())
                    .col(ColumnDef::new(Alias::new("handled_by_name")).string().null())
                    .col(ColumnDef::new(Alias::new("outcome")).string().null())
                    .col(ColumnDef::new(Alias::new("case_id")).string().null())
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("wellbeing_distress_signals_guild_id_guilds_fkey")
                    .from(Alias::new("wellbeing_distress_signals"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wellbeing_distress_signals_guild_id_handled_at")
                    .table(Alias::new("wellbeing_distress_signals"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("handled_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_wellbeing_distress_signals_created_at")
                    .table(Alias::new("wellbeing_distress_signals"))
                    .col(Alias::new("created_at"))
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
                    .name("wellbeing_distress_signals_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_wellbeing_distress_signals_guild_id_handled_at").table(Alias::new("wellbeing_distress_signals")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_wellbeing_distress_signals_created_at").table(Alias::new("wellbeing_distress_signals")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("wellbeing_distress_signals"))
                .to_owned())
            .await?;
        Ok(())
}
}
