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
                    .table(Alias::new("drop_claims"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("drop_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("amount")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("paid_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("attempted_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("attempts")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("abandoned_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("drop_claims_drop_id_drops_fkey")
                    .from(Alias::new("drop_claims"), Alias::new("drop_id"))
                    .to(Alias::new("drops"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("drop_claims_drop_id_user_id_uniq")
                    .table(Alias::new("drop_claims"))
                    .col(Alias::new("drop_id"))
                    .col(Alias::new("user_id"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_drop_claims_guild_id_created_at")
                    .table(Alias::new("drop_claims"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_drop_claims_guild_id_user_id_created_at")
                    .table(Alias::new("drop_claims"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("user_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_drop_claims_paid_at_abandoned_at_attempted_at")
                    .table(Alias::new("drop_claims"))
                    .col(Alias::new("paid_at"))
                    .col(Alias::new("abandoned_at"))
                    .col(Alias::new("attempted_at"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("drop_claims"))
                    .name("drop_claims_drop_id_drops_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("drop_claims_drop_id_user_id_uniq").table(Alias::new("drop_claims")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_drop_claims_guild_id_created_at").table(Alias::new("drop_claims")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_drop_claims_guild_id_user_id_created_at").table(Alias::new("drop_claims")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_drop_claims_paid_at_abandoned_at_attempted_at").table(Alias::new("drop_claims")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("drop_claims"))
                .to_owned())
            .await?;
        Ok(())
}
}
