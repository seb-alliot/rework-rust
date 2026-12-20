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
                    .table(Alias::new("scam_image_hashes"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guild_id")).string().null())
                    .col(ColumnDef::new(Alias::new("hash")).string().not_null())
                    .col(ColumnDef::new(Alias::new("phash")).string().null())
                    .col(ColumnDef::new(Alias::new("filename")).string().null())
                    .col(ColumnDef::new(Alias::new("source")).string().not_null().default("HONEYPOT"))
                    .col(ColumnDef::new(Alias::new("added_by")).string().null())
                    .col(ColumnDef::new(Alias::new("ocr_text")).string().null())
                    .col(ColumnDef::new(Alias::new("fingerprint")).string().null())
                    .col(ColumnDef::new(Alias::new("thumb")).string().null())
                    .col(ColumnDef::new(Alias::new("list_id")).string().null())
                    .col(ColumnDef::new(Alias::new("parent_id")).string().null())
                    .col(ColumnDef::new(Alias::new("status")).string().not_null().default("BLOCKED"))
                    .col(ColumnDef::new(Alias::new("hits")).integer().not_null().default(0))
                    .col(ColumnDef::new(Alias::new("last_seen_at")).timestamp_with_time_zone().null())
                    .col(ColumnDef::new(Alias::new("created_at")).timestamp_with_time_zone().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("scam_image_hashes_guild_id_guilds_fkey")
                    .from(Alias::new("scam_image_hashes"), Alias::new("guild_id"))
                    .to(Alias::new("guilds"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("scam_image_hashes_list_id_vision_lists_fkey")
                    .from(Alias::new("scam_image_hashes"), Alias::new("list_id"))
                    .to(Alias::new("vision_lists"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::NoAction)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("scam_image_hashes_guild_id_hash_uniq")
                    .table(Alias::new("scam_image_hashes"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("hash"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_scam_image_hashes_hash")
                    .table(Alias::new("scam_image_hashes"))
                    .col(Alias::new("hash"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_scam_image_hashes_guild_id_phash")
                    .table(Alias::new("scam_image_hashes"))
                    .col(Alias::new("guild_id"))
                    .col(Alias::new("phash"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_scam_image_hashes_list_id")
                    .table(Alias::new("scam_image_hashes"))
                    .col(Alias::new("list_id"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("scam_image_hashes"))
                    .name("scam_image_hashes_guild_id_guilds_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("scam_image_hashes"))
                    .name("scam_image_hashes_list_id_vision_lists_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("scam_image_hashes_guild_id_hash_uniq").table(Alias::new("scam_image_hashes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_scam_image_hashes_hash").table(Alias::new("scam_image_hashes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_scam_image_hashes_guild_id_phash").table(Alias::new("scam_image_hashes")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("idx_scam_image_hashes_list_id").table(Alias::new("scam_image_hashes")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("scam_image_hashes"))
                .to_owned())
            .await?;
        Ok(())
}
}
