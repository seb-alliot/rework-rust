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
                    .table(Alias::new("staff_evaluations"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("staff_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("evaluator_id")).string().null())
                    .col(ColumnDef::new(Alias::new("period_start")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("period_end")).timestamp_with_time_zone().not_null())
                    .col(ColumnDef::new(Alias::new("total_messages")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("total_voice_minutes")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("sanctions_handled")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("tickets_resolved")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("meetings_attended")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("meetings_total")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("absence_days")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("activity_score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("moderation_score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("presence_score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("overall_score")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("trend")).string().not_null().default("STABLE"))
                    .col(ColumnDef::new(Alias::new("trend_delta")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("manager_note")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("DRAFT"))
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .col(ColumnDef::new(Alias::new("updated_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("staff_evaluations_guild_id_guilds_fkey")
                    .from(Alias::new("staff_evaluations"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_evaluations_guild_id_staff_user_id")
                    .table(Alias::new("staff_evaluations"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("staff_user_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_evaluations_guild_id_period_end")
                    .table(Alias::new("staff_evaluations"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("period_end"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("staff_evaluations"))
                    .name("staff_evaluations_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_evaluations_guild_id_staff_user_id").table(Alias::new("staff_evaluations")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_staff_evaluations_guild_id_period_end").table(Alias::new("staff_evaluations")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("staff_evaluations"))
                .to_owned())
            .await?;
        Ok(())
}
}
