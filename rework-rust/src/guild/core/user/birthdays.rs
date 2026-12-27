//! `/api/user/me/birthdays`: the date a member gave a server for their
//! birthday.
//!
//! Reading and giving a date stay with the bot: it checks on Discord that
//! the member is in the server.
use runique::prelude::serde_json::json;
use runique::prelude::*;
use sea_orm::TransactionTrait;

use crate::network::data_server;
use base_auth::signed_in::SignedIn;
use base_database::db::now;
use base_web::response::Failure;
use entities_community_life::{birthday_config as settings, member_birthday as birthday};

#[derive(Deserialize)]
pub struct ServerInPath {
    guild_id: String,
}

/// `DELETE /api/user/me/birthdays/{guild_id}`: the member takes their date
/// back, even from a server they left or where birthdays are off: the line
/// is their own. The server's calendar is drawn again without them.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(ServerInPath { guild_id }): Path<ServerInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = data_server(db, &guild_id).await;
    let transaction = db.begin().await?;
    let removed = birthday::Entity::delete_many()
        .filter(birthday::Column::GuildId.eq(data_id.as_str()))
        .filter(birthday::Column::UserId.eq(session.user_id.as_str()))
        .exec(&transaction)
        .await?;
    if removed.rows_affected > 0 {
        // Without its key, the bot posts the calendar again at its next pass.
        settings::Entity::update_many()
            .col_expr(settings::Column::CalendarKey, Expr::value(None::<String>))
            .col_expr(settings::Column::UpdatedAt, Expr::value(now()))
            .filter(settings::Column::GuildId.eq(data_id.as_str()))
            .filter(settings::Column::CalendarChannelId.is_not_null())
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
