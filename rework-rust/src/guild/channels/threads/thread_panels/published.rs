//! A panel saved, published or removed: its message on Discord follows.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use super::{
    ActiveModel, Doing, Entity, JOURNAL, Model, ShownThreadPanelStats, check_channels, enter,
    refusal_message, refused, sent_panel::panel_in, shown,
};
use crate::threads::thread_rows;
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{
    requests::messages::{
        self, Embed, Message,
        components::{Button, Component, Style},
    },
    server_content::server::{self, kind},
};
use base_web::{request::JsonBody, response::Failure};
use entities_channels::panel_thread as thread;
use guild_core::{
    access::{InGuild, Own},
    journal,
};

/// What the bot reads a button of a panel by, before the panel and the button.
const OPENS: &str = "tpanel:open";
const MOST_IN_ROW: usize = 5;
/// The colour of a panel that lost its own.
const USUAL_COLOUR: u32 = 0x58_65_F2;

#[derive(Deserialize)]
pub struct PanelInPath {
    id: String,
}

/// A panel once saved.
pub struct SavedPanel {
    pub panel: Model,
    /// Why its message, already published, couldn't be written again.
    pub not_published: Option<String>,
}

/// `PUT /auto-thread/panels/{id}`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PanelInPath { id }): Path<PanelInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let _turn = thread_rows::wait_for_turn(&member.guild_id, &id).await;
    let saved = save(&engine, &member, &id, &body).await?;
    thread_rows::settle_parent(&engine, &member.guild_id, &id).await;

    let threads = search!(thread::Entity => PanelId eq id.as_str())
        .into_select()
        .select_only()
        .column_as(thread::Column::ThreadId.count(), "threads")
        .column_as(thread::Column::ClosedAt.count(), "closed")
        .into_tuple::<(i64, i64)>()
        .one(db)
        .await?;
    let (total, closed) = threads.unwrap_or_default();
    let stats = ShownThreadPanelStats {
        total,
        open: total - closed,
    };
    Ok(Json(json!({
        "ok": true,
        "panel": shown(&saved.panel, stats),
        "publishError": saved.not_published,
    }))
    .into_response())
}

/// `POST /auto-thread/panels/{id}/publish`
pub async fn publish(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PanelInPath { id }): Path<PanelInPath>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    let message_id = publish_again(&engine, &member, &id).await?;
    Ok(Json(json!({ "ok": true, "messageId": message_id })).into_response())
}

/// `DELETE /auto-thread/panels/{id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(PanelInPath { id }): Path<PanelInPath>,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Removing).await?;
    remove_panel(&engine, &member, &id).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Writes the panel `id` whole, and its message when it has one. The caller holds its
/// turn (`thread_rows::wait_for_turn`), then settles it.
pub async fn save(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
    sent: &Value,
) -> Result<SavedPanel, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let before = panel_of(db, guild_id, id).await?;
    let channel_id = sent["channelId"].as_str().unwrap_or_default();
    let checked = panel_in(sent).map_err(refusal_message)?;
    let server = server::server(guild_id).await?;
    check_channels((*server).as_ref(), channel_id, &checked)?;

    let has_moved = channel_id != before.channel_id;
    let mut changes = ActiveModel {
        id: Set(before.id.clone()),
        channel_id: Set(channel_id.to_string()),
        name: Set(checked.name),
        enabled: Set(checked.enabled),
        title: Set(checked.title),
        description: Set(checked.description),
        color: Set(checked.colour),
        image_url: Set(checked.image_url),
        log_channel_id: Set(checked.log_channel_id),
        buttons: Set(checked.buttons),
        ..Default::default()
    };
    if has_moved {
        changes.message_id = Set(None);
    }
    let mut panel = changes.update(db).await?;
    if has_moved {
        // Left there, it would go on opening threads.
        take_down(&before).await;
    }
    let mut not_published = None;
    if panel.message_id.is_some() {
        match write_message(db, &panel).await {
            Ok(message_id) => panel.message_id = Some(message_id),
            Err(failure) => {
                let why = failure.said();
                not_published =
                    Some(why.unwrap_or_else(|| t("api.thread_panel_not_updated").into_owned()));
            }
        }
    }

    let state = if panel.enabled {
        "actif"
    } else {
        "désactivé"
    };
    let action = "Modification d’un panneau de discussion";
    let details = format!("« {} » ({state}).", panel.name);
    changed(engine, member, action, &details, &panel.channel_id).await;
    Ok(SavedPanel {
        panel,
        not_published,
    })
}

/// Posts the message of the panel `id`, or writes over the one it has; gives its id.
pub async fn publish_again(
    engine: &AEngine,
    member: &InGuild,
    id: &str,
) -> Result<String, Failure> {
    let _turn = thread_rows::wait_for_turn(&member.guild_id, id).await;
    let panel = panel_of(&engine.db, &member.guild_id, id).await?;
    let message_id = write_message(&engine.db, &panel).await?;
    let action = "Publication d’un panneau de discussion";
    let channel_id = &panel.channel_id;
    let details = format!("« {} » publié dans le salon {channel_id}.", panel.name);
    changed(engine, member, action, &details, channel_id).await;
    Ok(message_id)
}

/// Removes the panel `id` with its message.
pub async fn remove_panel(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let guild_id = member.guild_id.as_str();
    let _turn = thread_rows::wait_for_turn(guild_id, id).await;
    let panel = panel_of(&engine.db, guild_id, id).await?;
    Entity::delete_by_id(panel.id.as_str())
        .exec(&engine.db)
        .await?;
    take_down(&panel).await;
    thread_rows::settle_parent(engine, guild_id, id).await;
    let action = "Suppression d’un panneau de discussion";
    let details = format!("« {} » supprimé.", panel.name);
    changed(engine, member, action, &details, &panel.channel_id).await;
    Ok(())
}

async fn panel_of(db: &ADb, guild_id: &str, id: &str) -> Result<Model, Failure> {
    let found = search!(Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await?;
    found.ok_or_else(|| {
        let why = t("api.thread_panel_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })
}

async fn changed(
    engine: &AEngine,
    member: &InGuild,
    action: &str,
    details: &str,
    channel_id: &str,
) {
    forget_server_at_once(engine, &member.guild_id).await;
    let entry = journal::Entry {
        module: JOURNAL,
        action,
        details,
        kind: "Manuel",
        channel_id: Some(channel_id),
    };
    journal::note(&engine.db, member, entry).await;
}

/// The message of `panel`, written over or posted; the panel keeps the id of a new one.
async fn write_message(db: &ADb, panel: &Model) -> Result<String, Failure> {
    let buttons = panel.buttons.as_array().filter(|each| !each.is_empty());
    let Some(buttons) = buttons else {
        return Err(refused(&t("api.thread_panel_without_button")));
    };
    let server = server::server(&panel.guild_id).await?;
    let channel = (*server)
        .as_ref()
        .and_then(|server| server.channel(&panel.channel_id));
    let takes_messages = channel.is_some_and(|channel| {
        matches!(
            channel.kind,
            kind::TEXT | kind::ANNOUNCEMENT | kind::VOICE | kind::STAGE
        )
    });
    if !takes_messages {
        return Err(refused(&t("api.thread_panel_channel_gone")));
    }

    let colour = panel.color.trim_start_matches('#');
    let embed = Embed {
        title: panel.title.clone(),
        description: (!panel.description.is_empty()).then(|| panel.description.clone()),
        color: u32::from_str_radix(colour, 16).unwrap_or(USUAL_COLOUR),
        image: panel.image_url.clone(),
        ..Default::default()
    };
    let rows = buttons.chunks(MOST_IN_ROW);
    let rows = rows.map(|row| {
        let row = row.iter().map(|button| drawn(&panel.id, button));
        Component::buttons(row.collect())
    });
    let message = Message::embed(embed).with_components(rows.collect());
    let posted = panel.message_id.as_deref();
    let message_id = messages::edit_or_post(&panel.channel_id, posted, &message).await?;
    if posted != Some(message_id.as_str()) {
        let changes = ActiveModel {
            id: Set(panel.id.clone()),
            message_id: Set(Some(message_id.clone())),
            ..Default::default()
        };
        changes.update(db).await?;
    }
    Ok(message_id)
}

fn drawn(panel_id: &str, button: &Value) -> Button {
    let text = |name: &str| button[name].as_str().unwrap_or_default();
    let style = match text("style") {
        "secondary" => Style::Secondary,
        "success" => Style::Success,
        "danger" => Style::Danger,
        _ => Style::Primary,
    };
    let id = format!("{OPENS}:{panel_id}:{}", text("id"));
    Button::new(style, id, text("label")).with_emoji(text("emoji"))
}

/// Removes the message of `panel`. One that stays opens nothing more: the bot no longer
/// finds its panel there.
async fn take_down(panel: &Model) {
    let Some(message_id) = &panel.message_id else {
        return;
    };
    if let Err(error) = messages::remove(&panel.channel_id, message_id, "").await {
        tracing::warn!(%error, panel = panel.id, "message du panneau non retiré");
    }
}
