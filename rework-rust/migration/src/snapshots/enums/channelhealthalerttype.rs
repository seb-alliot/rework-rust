use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_type(
                sea_query::extension::postgres::Type::create()
                    .as_enum(Alias::new("channelhealthalerttype"))
                    .values([Alias::new("SPLIT_SUGGESTED"), Alias::new("SPLIT_AUTO"), Alias::new("ARCHIVE_SUGGESTED"), Alias::new("ARCHIVE_AUTO"), Alias::new("MERGE_SUGGESTED")])
                    .to_owned(),
            )
            .await?;
        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_type(
                sea_query::extension::postgres::Type::drop()
                    .name(Alias::new("channelhealthalerttype"))
                    .to_owned(),
            )
            .await?;
        Ok(())
}
}
