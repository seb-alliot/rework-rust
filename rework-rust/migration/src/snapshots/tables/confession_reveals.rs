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
                    .table(Alias::new("confession_reveals"))
                    .if_not_exists()
                    .col(ColumnDef::new(Alias::new("id")).string().not_null().primary_key())
                    .col(ColumnDef::new(Alias::new("guildId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("confessionId")).string().not_null())
                    .col(ColumnDef::new(Alias::new("replyId")).string().null())
                    .col(ColumnDef::new(Alias::new("revealedBy")).string().not_null())
                    .col(ColumnDef::new(Alias::new("reason")).string().null())
                    .col(ColumnDef::new(Alias::new("createdAt")).date_time().not_null().default(Expr::current_timestamp()))
                    .to_owned()
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("confession_reveals_confessionId_fkey")
                    .from(Alias::new("confession_reveals"), Alias::new("confessionId"))
                    .to(Alias::new("confessions"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_foreign_key(
                ForeignKey::create()
                    .name("confession_reveals_replyId_fkey")
                    .from(Alias::new("confession_reveals"), Alias::new("replyId"))
                    .to(Alias::new("confession_replies"), Alias::new("id"))
                    .on_delete(ForeignKeyAction::Cascade)
                    .on_update(ForeignKeyAction::Cascade)
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("confession_reveals_guildId_createdAt_idx")
                    .table(Alias::new("confession_reveals"))
                    .col(Alias::new("guildId"))
                    .col(Alias::new("createdAt"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("confession_reveals_confessionId_idx")
                    .table(Alias::new("confession_reveals"))
                    .col(Alias::new("confessionId"))
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("confession_reveals_replyId_idx")
                    .table(Alias::new("confession_reveals"))
                    .col(Alias::new("replyId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("confession_reveals"))
                    .name("confession_reveals_confessionId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_foreign_key(
                ForeignKey::drop()
                    .table(Alias::new("confession_reveals"))
                    .name("confession_reveals_replyId_fkey")
                    .to_owned(),
            )
            .await?;

        manager
            .drop_index(Index::drop().name("confession_reveals_guildId_createdAt_idx").table(Alias::new("confession_reveals")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("confession_reveals_confessionId_idx").table(Alias::new("confession_reveals")).to_owned())
            .await?;

        manager
            .drop_index(Index::drop().name("confession_reveals_replyId_idx").table(Alias::new("confession_reveals")).to_owned())
            .await?;

        manager
            .drop_table(Table::drop()
                .table(Alias::new("confession_reveals"))
                .to_owned())
            .await?;
        Ok(())
}
}
