//! A few columns of the row of a server.
use std::future::Future;

use runique::{
    prelude::DbErr,
    sea_orm::{ConnectionTrait, EntityTrait, PartialModelTrait},
};

use entities_servers::guild;

pub trait ServerPart: PartialModelTrait {
    /// `None` for a server the database doesn't know.
    fn of_server(
        db: &impl ConnectionTrait,
        guild_id: &str,
    ) -> impl Future<Output = Result<Option<Self>, DbErr>> + Send;
}

impl<Part: PartialModelTrait + Send> ServerPart for Part {
    async fn of_server(db: &impl ConnectionTrait, guild_id: &str) -> Result<Option<Self>, DbErr> {
        guild::Entity::find_by_id(guild_id)
            .into_partial_model()
            .one(db)
            .await
    }
}
