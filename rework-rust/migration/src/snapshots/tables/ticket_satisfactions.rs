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
                    .table(Alias::new("ticket_satisfactions"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("ticket_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staff_id")).string().null())
                    .col(ColumnDef::new(Alias::new("rating")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("comment")).string().null())
                    .col(ColumnDef::new(Alias::new("responded_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("comment_prompt_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("comment_prompt_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("comment_prompt_expires_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("review_log_channel_id")).string().null())
                    .col(ColumnDef::new(Alias::new("review_log_message_id")).string().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("ticket_satisfactions_guild_id_guilds_fkey")
                    .from(Alias::new("ticket_satisfactions"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("ticket_satisfactions_guild_id_ticket_id_user_id_uniq")
                    .table(Alias::new("ticket_satisfactions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("ticket_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_ticket_satisfactions_guild_id_staff_id")
                    .table(Alias::new("ticket_satisfactions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("staff_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_ticket_satisfactions_guild_id_created_at")
                    .table(Alias::new("ticket_satisfactions"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_ticket_satisfactions_comment_prompt_expires_at")
                    .table(Alias::new("ticket_satisfactions"))
                    .col(Alias::new("comment_prompt_expires_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("ticket_satisfactions"))
                    .name("ticket_satisfactions_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("ticket_satisfactions_guild_id_ticket_id_user_id_uniq").table(Alias::new("ticket_satisfactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_ticket_satisfactions_guild_id_staff_id").table(Alias::new("ticket_satisfactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_ticket_satisfactions_guild_id_created_at").table(Alias::new("ticket_satisfactions")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_ticket_satisfactions_comment_prompt_expires_at").table(Alias::new("ticket_satisfactions")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("ticket_satisfactions"))
                .to_owned())
            .await?;
        Ok(())
}
}
