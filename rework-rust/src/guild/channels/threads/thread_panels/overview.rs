//! `GET /auto-thread/panels`: the panels, how many threads each one opened,
//! and the tags of the forums their buttons may post in.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::threads::auto_threads::{Doing, enter};
use base::{
    common::{database::whole_row::whole_row, web::response::Failure},
    discord::server_content::server::{self, kind},
};
use entities_channels::{panel_thread as thread, thread_panel as panel};
use guild_core::access::Own;

#[derive(Serialize)]
pub struct PanelsAnswer {
    pub panels: Vec<Value>,
    pub forums: Vec<Value>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();

    // The threads still open are those without a closing date.
    let threads = thread::Entity::find()
        .select_only()
        .column(thread::Column::PanelId)
        .column_as(thread::Column::ThreadId.count(), "threads")
        .column_as(thread::Column::ClosedAt.count(), "closed")
        .filter(thread::Column::GuildId.eq(guild_id))
        .group_by(thread::Column::PanelId)
        .into_tuple::<(String, i64, i64)>()
        .all(db);
    let panels = panel::Entity::find()
        .filter(panel::Column::GuildId.eq(guild_id))
        .order_by_asc(panel::Column::CreatedAt)
        .all(db);
    let (read, server) = tokio::join!(
        async { tokio::try_join!(panels, threads) },
        server::server(guild_id)
    );
    let (panels, threads) = read?;

    let panels: Vec<Value> = panels
        .iter()
        .map(|panel| {
            let counted = threads.iter().find(|(id, ..)| *id == panel.id);
            let (total, closed) = counted.map_or((0, 0), |(_, total, closed)| (*total, *closed));
            let mut shown = whole_row(panel);
            shown["stats"] = json!({ "total": total, "open": total - closed });
            shown
        })
        .collect();
    // The page still lists the panels when Discord doesn't answer.
    let server = server.ok();
    let forums: Vec<_> = server
        .as_deref()
        .and_then(Option::as_ref)
        .map(|server| server.channels.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|channel| matches!(channel.kind, kind::FORUM | kind::MEDIA))
        .map(|forum| {
            let tags: Vec<_> = forum
                .available_tags
                .iter()
                .map(|tag| json!({ "id": tag.id, "name": tag.name, "emoji": tag.emoji_name }))
                .collect();
            json!({ "id": forum.id, "name": forum.name, "tags": tags })
        })
        .collect();
    Ok(Json(PanelsAnswer { panels, forums }).into_response())
}
