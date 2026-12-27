//! `…/recruitment/panels`: the Discord messages listing which positions are
//! open, with a button to apply.
use runique::prelude::Serialize;
use runique::prelude::*;

use base_web::response::Failure;
use base_writing::format::IsoDate;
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
    let panels: Vec<_> = panels.iter().map(ShownPanel::from).collect();
    Ok(Json(PanelsAnswer { panels }).into_response())
}

/// A Discord message listing the open positions.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownPanel<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub message_id: Option<&'a str>,
    pub title: &'a str,
    pub form_ids: &'a [String],
    pub created_at: IsoDate,
    pub updated_at: IsoDate,
}

impl<'a> From<&'a panel::Model> for ShownPanel<'a> {
    fn from(panel: &'a panel::Model) -> Self {
        Self {
            id: &panel.id,
            guild_id: &panel.guild_id,
            channel_id: &panel.channel_id,
            message_id: panel.message_id.as_deref(),
            title: &panel.title,
            form_ids: panel.form_ids.as_deref().unwrap_or_default(),
            created_at: IsoDate(panel.created_at),
            updated_at: IsoDate(panel.updated_at),
        }
    }
}
