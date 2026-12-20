use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_type(
                sea_query::extension::postgres::Type::create()
                    .as_enum(Alias::new("adminpermissionrequesttype"))
                    .values([Alias::new("ROLE_CREATE"), Alias::new("ROLE_PERMISSION_EDIT"), Alias::new("MEMBER_ROLE_GRANT")])
                    .to_owned(),
            )
            .await?;
        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_type(
                sea_query::extension::postgres::Type::drop()
                    .name(Alias::new("adminpermissionrequesttype"))
                    .to_owned(),
            )
            .await?;
        Ok(())
}
}
