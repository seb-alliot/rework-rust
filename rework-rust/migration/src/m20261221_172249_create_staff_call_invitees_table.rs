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
                    .table(Alias::new("staff_call_invitees"))
                    .if_not_exists()
                    .col(
                        ColumnDef::new(Alias::new("id"))
                            .string()
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(Alias::new("callId")).string().not_null())
                    .col(
                        ColumnDef::new(Alias::new("staffUserId"))
                            .string()
                            .not_null(),
                    )
                    .col(ColumnDef::new(Alias::new("joinedAt")).date_time().null())
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_call_invitees_callId_fkey")
                            .from(Alias::new("staff_call_invitees"), Alias::new("callId"))
                            .to(Alias::new("staff_calls"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .foreign_key(
                        ForeignKey::create()
                            .name("staff_call_invitees_staffUserId_fkey")
                            .from(Alias::new("staff_call_invitees"), Alias::new("staffUserId"))
                            .to(Alias::new("staff_members"), Alias::new("id"))
                            .on_delete(ForeignKeyAction::Cascade)
                            .on_update(ForeignKeyAction::Cascade),
                    )
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("staff_call_invitees_callId_staffUserId_key")
                    .table(Alias::new("staff_call_invitees"))
                    .col(Alias::new("callId"))
                    .col(Alias::new("staffUserId"))
                    .unique()
                    .to_owned(),
            )
            .await?;

        manager
            .create_index(
                Index::create()
                    .name("idx_staff_call_invitees_staffUserId")
                    .table(Alias::new("staff_call_invitees"))
                    .col(Alias::new("staffUserId"))
                    .to_owned(),
            )
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(
                Table::drop()
                    .table(Alias::new("staff_call_invitees"))
                    .to_owned(),
            )
            .await?;
        Ok(())
    }
}
