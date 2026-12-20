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
                    .table(Alias::new("sanction_evidence_files"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("sanction_id")).string().null())
                    .col(ColumnDef::new(Alias::new("file_name")).string().not_null())
                    .col(ColumnDef::new(Alias::new("mime_type")).string().not_null())
                    .col(ColumnDef::new(Alias::new("size")).integer().not_null())
                    .col(ColumnDef::new(Alias::new("data")).blob().not_null())
                    .col(ColumnDef::new(Alias::new("uploaded_by_user_id")).string().not_null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("sanction_evidence_files_guild_id_guilds_fkey")
                    .from(Alias::new("sanction_evidence_files"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("sanction_evidence_files_sanction_id_sanctions_fkey")
                    .from(Alias::new("sanction_evidence_files"), Alias::new("sanction_id"))
                    .to(Alias::new("sanctions"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::SetNull)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanction_evidence_files_guild_id_sanction_id")
                    .table(Alias::new("sanction_evidence_files"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("sanction_id"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanction_evidence_files_guild_id_created_at")
                    .table(Alias::new("sanction_evidence_files"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("created_at"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_sanction_evidence_files_sanction_id")
                    .table(Alias::new("sanction_evidence_files"))
                    .col(Alias::new("sanction_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("sanction_evidence_files"))
                    .name("sanction_evidence_files_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("sanction_evidence_files"))
                    .name("sanction_evidence_files_sanction_id_sanctions_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("idx_sanction_evidence_files_guild_id_sanction_id").table(Alias::new("sanction_evidence_files")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_sanction_evidence_files_guild_id_created_at").table(Alias::new("sanction_evidence_files")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_sanction_evidence_files_sanction_id").table(Alias::new("sanction_evidence_files")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("sanction_evidence_files"))
                .to_owned())
            .await?;
        Ok(())
}
}
