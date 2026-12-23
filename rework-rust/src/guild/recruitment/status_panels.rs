//! `…/recruitment/panels`: the Discord messages listing which positions are
//! open, with a button to apply.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    common::{format::iso_date, response::Failure},
    entities::recruitment_panel as panel,
    guild::{
        access::InGuild,
        recruitment_forms::{Doing, enter},
    },
};

/// `GET /recruitment/panels`: the panels of the server, the oldest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    // A panel is a Discord message: it stays with its own server in a network.
    let panels = panel::Entity::find()
        .filter(panel::Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_asc(panel::Column::CreatedAt)
        .all(db)
        .await?;
    let panels: Vec<Value> = panels.iter().map(shown).collect();
    Ok(Json(json!({ "panels": panels })).into_response())
}

fn shown(panel: &panel::Model) -> Value {
    json!({
        "id": panel.id,
        "guildId": panel.guild_id,
        "channelId": panel.channel_id,
        "messageId": panel.message_id,
        "title": panel.title,
        "formIds": panel.form_ids.as_deref().unwrap_or_default(),
        "createdAt": iso_date(&panel.created_at),
        "updatedAt": iso_date(&panel.updated_at),
    })
}
