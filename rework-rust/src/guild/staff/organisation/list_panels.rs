//! `/staff/list-panels`: the messages listing the staff in the channels of the
//! server. They belong to the server itself, even inside a network. `published_panels`
//! posts them and writes them again.
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::prelude::*;

use crate::{enter, refused};
use base_discord::requests::api;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_team::staff_list_panel::{Column, Entity, Model};
use guild_core::access::InGuild;

#[derive(Serialize)]
pub struct PanelsAnswer<'a> {
    pub panels: Vec<ListedPanel<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedPanel<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub message_id: Option<&'a str>,
    pub title: &'a str,
    pub hierarchy_id: Option<&'a str>,
    pub render_hash: Option<&'a str>,
    pub created_at: IsoDate,
    pub updated_at: IsoDate,
}

impl<'a> From<&'a Model> for ListedPanel<'a> {
    fn from(panel: &'a Model) -> Self {
        Self {
            id: &panel.id,
            guild_id: &panel.guild_id,
            channel_id: &panel.channel_id,
            message_id: panel.message_id.as_deref(),
            title: &panel.title,
            hierarchy_id: panel.hierarchy_id.as_deref(),
            render_hash: panel.render_hash.as_deref(),
            created_at: IsoDate(panel.created_at),
            updated_at: IsoDate(panel.updated_at),
        }
    }
}

/// `GET /staff/list-panels`, the oldest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;

    let panels = search!(Entity => GuildId eq member.guild_id.as_str(), asc CreatedAt)
        .all(db)
        .await?;
    let panels: Vec<_> = panels.iter().map(ListedPanel::from).collect();
    Ok(Json(PanelsAnswer { panels }).into_response())
}

#[derive(Deserialize)]
pub struct PanelInPath {
    pub panel_id: String,
}

/// `DELETE /staff/list-panels/{panel_id}`, with its message on Discord.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(PanelInPath { panel_id }): Path<PanelInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;

    let Some((channel_id, message_id)) = search!(Entity =>
        Id eq panel_id.as_str(), GuildId eq member.guild_id.as_str())
    .into_select()
    .select_only()
    .columns([Column::ChannelId, Column::MessageId])
    .into_tuple::<(String, Option<String>)>()
    .one(db)
    .await?
    else {
        let why = "bot.x9_stafflist_err_panel_not_found";
        return Err(refused(StatusCode::NOT_FOUND, why));
    };
    if let Some(message_id) = message_id {
        let message = format!("/channels/{channel_id}/messages/{message_id}");
        // The message may be gone already, or its channel closed to the bot.
        if let Err(error) = api::remove(&message, "").await {
            tracing::warn!(%error, "message d'un panneau de staff non supprimé");
        }
    }
    Entity::delete_by_id(panel_id).exec(db).await?;

    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
