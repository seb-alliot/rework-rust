//! `/api/admin/broadcast`: the announcements sent to every server. Sending one,
//! and choosing the channels they go to, stay with the bot.
pub mod media;
pub mod templates;

use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use crate::{Admin, Decision};
use base::{
    common::{
        database::{db::now, whole_row::whole_row},
        web::{request::non_empty, response::Failure},
    },
    discord::server_content::emojis,
};
use entities_kotbo_admin::{broadcast_delivery as delivery, broadcast_log as announcement};

const MOST_DELIVERIES: u64 = 1000;
const SCHEDULED: &str = "SCHEDULED";
const CANCELLED: &str = "CANCELLED";

#[derive(Serialize)]
pub struct EmojisAnswer {
    pub emojis: Vec<Value>,
}

/// `GET /api/admin/broadcast/emojis`: the bot's own emojis, for the editor.
pub async fn read_emojis(_: Admin) -> Response {
    let emojis: Vec<_> = emojis::on_discord()
        .await
        .iter()
        .map(|emoji| {
            json!({
                "key": emoji.key,
                "discordName": emoji.name,
                "formatted": emoji.written,
                "unicode": emoji.glyph,
            })
        })
        .collect();
    Json(EmojisAnswer {
        emojis: emojis.clone(),
    })
    .into_response()
}

#[derive(Deserialize)]
pub struct AnnouncementInPath {
    announcement_id: String,
}

#[derive(Deserialize)]
pub struct Asked {
    /// `SENT`, `FAILED` or `SKIPPED`; `ALL` for every one.
    #[serde(default, deserialize_with = "non_empty")]
    status: Option<String>,
}

#[derive(Serialize)]
pub struct DeliveriesAnswer {
    pub deliveries: Vec<Value>,
}

/// `GET /api/admin/broadcast/{announcement_id}/deliveries`: what became of it
/// on each server.
pub async fn read_deliveries(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Path(AnnouncementInPath { announcement_id }): Path<AnnouncementInPath>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let mut deliveries =
        delivery::Entity::find().filter(delivery::Column::BroadcastId.eq(announcement_id));
    if let Some(status) = asked.status.filter(|status| status != "ALL") {
        deliveries = deliveries.filter(delivery::Column::Status.eq(status));
    }
    let deliveries = deliveries
        .order_by_asc(delivery::Column::Status)
        .order_by_asc(delivery::Column::GuildName)
        .limit(MOST_DELIVERIES)
        .all(&engine.db)
        .await?;
    let deliveries: Vec<Value> = deliveries.iter().map(whole_row).collect();
    Ok(Json(DeliveriesAnswer { deliveries }).into_response())
}

/// `POST /api/admin/broadcast/{announcement_id}/cancel`: only one that waits
/// for its time.
pub async fn cancel(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
    Path(AnnouncementInPath { announcement_id }): Path<AnnouncementInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cancelled = announcement::Entity::update_many()
        .set(announcement::ActiveModel {
            status: Set(CANCELLED.to_string()),
            cancelled_by: Set(Some(admin.session.user_id.clone())),
            finished_at: Set(Some(now())),
            ..Default::default()
        })
        .filter(announcement::Column::Id.eq(announcement_id.as_str()))
        .filter(announcement::Column::Status.eq(SCHEDULED))
        .exec(db)
        .await?;
    if cancelled.rows_affected == 0 {
        let why = t("api.broadcast_not_cancellable");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let decision = Decision {
        action: "broadcast.cancel",
        target_type: Some("broadcast"),
        target_id: Some(&announcement_id),
        summary: "Annonce programmée annulée".to_string(),
        metadata: None,
    };
    admin.log(db, decision).await;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// `DELETE /api/admin/broadcast/{announcement_id}`: takes it off the history,
/// with its deliveries and its answers. One already gone is no failure.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Path(AnnouncementInPath { announcement_id }): Path<AnnouncementInPath>,
) -> Result<Response, Failure> {
    announcement::Entity::delete_by_id(announcement_id)
        .exec(&engine.db)
        .await?;
    Ok(Json(json!({ "ok": true })).into_response())
}
