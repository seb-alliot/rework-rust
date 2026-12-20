use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_type(
                sea_query::extension::postgres::Type::create()
                    .as_enum(Alias::new("banappealsanctionsanctiontype"))
                    .values([Alias::new("WARN"), Alias::new("KICK"), Alias::new("TIMEOUT"), Alias::new("TEMP_BAN"), Alias::new("BAN"), Alias::new("SOFTBAN"), Alias::new("JAIL")])
                    .to_owned(),
            )
            .await?;
        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_type(
                sea_query::extension::postgres::Type::drop()
                    .name(Alias::new("banappealsanctionsanctiontype"))
                    .to_owned(),
            )
            .await?;
        Ok(())
}
}
