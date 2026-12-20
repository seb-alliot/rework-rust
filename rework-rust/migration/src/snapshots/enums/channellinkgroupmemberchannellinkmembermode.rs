use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_type(
                sea_query::extension::postgres::Type::create()
                    .as_enum(Alias::new("channellinkgroupmemberchannellinkmembermode"))
                    .values([Alias::new("BOTH"), Alias::new("SEND_ONLY"), Alias::new("RECEIVE_ONLY")])
                    .to_owned(),
            )
            .await?;
        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_type(
                sea_query::extension::postgres::Type::drop()
                    .name(Alias::new("channellinkgroupmemberchannellinkmembermode"))
                    .to_owned(),
            )
            .await?;
        Ok(())
}
}
