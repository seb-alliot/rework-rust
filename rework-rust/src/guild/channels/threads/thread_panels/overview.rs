//! `GET /auto-thread/panels`: the panels, how many threads each one opened,
//! and the tags of the forums their buttons may post in.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use crate::threads::auto_threads::{Doing, enter};
use base_database::whole_row::whole_row;
use base_discord::server_content::server::{self, kind};
use base_web::response::Failure;
use entities_channels::{panel_thread as thread, thread_panel as panel};
use guild_core::access::Own;

#[derive(Serialize)]
pub struct PanelsAnswer<'a> {
    pub panels: Vec<ListedPanel>,
    pub forums: Vec<ListedForum<'a>>,
}

/// A panel, with its columns.
#[derive(Serialize)]
pub struct ListedPanel {
    #[serde(flatten)]
    pub panel: Value,
    pub stats: PanelStats,
}

#[derive(Serialize)]
pub struct PanelStats {
    pub total: i64,
    pub open: i64,
}

#[derive(Serialize)]
pub struct ListedForum<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub tags: Vec<ListedTag<'a>>,
}

#[derive(Serialize)]
pub struct ListedTag<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub emoji: Option<&'a str>,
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

    let panels = panels.iter().map(|panel| {
        let counted = threads.iter().find(|(id, ..)| *id == panel.id);
        let (total, closed) = counted.map_or((0, 0), |(_, total, closed)| (*total, *closed));
        ListedPanel {
            panel: whole_row(panel),
            stats: PanelStats {
                total,
                open: total - closed,
            },
        }
    });
    let panels = panels.collect();
    // The page still lists the panels when Discord doesn't answer.
    let server = server.ok();
    let forums: Vec<_> = server
        .as_deref()
        .and_then(Option::as_ref)
        .map(|server| server.channels.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|channel| matches!(channel.kind, kind::FORUM | kind::MEDIA))
        .map(|forum| ListedForum {
            id: &forum.id,
            name: &forum.name,
            tags: forum
                .available_tags
                .iter()
                .map(|tag| ListedTag {
                    id: &tag.id,
                    name: &tag.name,
                    emoji: tag.emoji_name.as_deref(),
                })
                .collect(),
        })
        .collect();
    Ok(Json(PanelsAnswer { panels, forums }).into_response())
}
