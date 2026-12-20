use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_type(
                sea_query::extension::postgres::Type::create()
                    .as_enum(Alias::new("questtype"))
                    .values([Alias::new("SEND_MESSAGES"), Alias::new("VOICE_MINUTES"), Alias::new("REACT_MESSAGES"), Alias::new("WIN_GAME"), Alias::new("EARN_COINS"), Alias::new("GIVE_REP"), Alias::new("CREATE_THREADS"), Alias::new("REPLY_MESSAGES")])
                    .to_owned(),
            )
            .await?;
        Ok(())
}

async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_type(
                sea_query::extension::postgres::Type::drop()
                    .name(Alias::new("questtype"))
                    .to_owned(),
            )
            .await?;
        Ok(())
}
}
