//! `…/recruitment/panels`: the Discord messages listing which positions are
//! open, with a button to apply.
use runique::prelude::Serialize;
use runique::prelude::*;

use base::common::{web::response::Failure, writing::format::iso_date};
use entities_questionnaires::recruitment_panel as panel;
use guild_core::access::InGuild;
use guild_recruitment_forms::{Doing, enter};

#[derive(Serialize)]
pub struct PanelsAnswer<'a> {
    pub panels: Vec<ShownPanel<'a>>,
}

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
    let panels: Vec<_> = panels.iter().map(panel_as_json).collect();
    Ok(Json(PanelsAnswer { panels }).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPanel<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub message_id: Option<&'a str>,
    pub title: &'a str,
    pub form_ids: &'a [String],
    pub created_at: String,
    pub updated_at: String,
}

fn panel_as_json(panel: &panel::Model) -> ShownPanel<'_> {
    ShownPanel {
        id: &panel.id,
        guild_id: &panel.guild_id,
        channel_id: &panel.channel_id,
        message_id: panel.message_id.as_deref(),
        title: &panel.title,
        form_ids: panel.form_ids.as_deref().unwrap_or_default(),
        created_at: iso_date(&panel.created_at),
        updated_at: iso_date(&panel.updated_at),
    }
}
