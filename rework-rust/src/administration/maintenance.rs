//! `GET /api/admin/config`: whether the bot is closed for maintenance. Closing
//! it stays with the bot, which keeps that in memory.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::Admin;
use crate::{
    common::{db::read_column, response::Failure},
    entities::bot_global_config::{Column, Entity},
};

const MAINTENANCE: &str = "MAINTENANCE_MODE";

pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let saved =
        read_column::<Entity, String>(&engine.db, Column::Value, (Column::Key, MAINTENANCE))
            .await?;
    let is_on = saved.as_deref() == Some("true");
    Ok(Json(json!({ "maintenance": is_on })).into_response())
}
