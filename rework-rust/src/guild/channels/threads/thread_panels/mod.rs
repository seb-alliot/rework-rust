//! `/api/dashboard/guilds/{guild_id}/auto-thread/panels`: the panels, messages
//! whose buttons each open a thread or a forum post after a form, and a new
//! one.
//!
//! Its buttons are also changed one at a time (`buttons`); its message on Discord is
//! written once the panel is saved with them (`published`).
//!
//! The bot reads a panel with `applied`, opens its threads as `opening` lets it, names them
//! with `naming`, and keeps whose they are in `opened`.
pub mod applied;
pub mod banned;
pub mod buttons;
pub mod join_requests;
pub mod naming;
pub mod on_discord;
pub mod opened;
pub mod opening;
pub mod overview;
pub mod published;
mod sent_panel;

use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::*,
    translation::{t, tf},
};

pub use self::sent_panel::SLOWMODE_SECONDS;
use super::{
    auto_threads::{Doing, enter},
    thread_panels::sent_panel::{Aim, MOST_BUTTONS, Panel, Wrong, panel_in},
};
use base_discord::server_content::server::{self, Server, kind};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use entities_channels::thread_panel::{ActiveModel, Entity, Model};
use guild_core::{access::Own, hold_server, journal};

const MOST_PER_SERVER: u64 = 25;
const JOURNAL: &str = "Auto-Thread";
/// The colour of a panel that lost its own.
const USUAL_COLOUR: u32 = 0x58_65_F2;

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

fn refusal_message(wrong: Wrong) -> Failure {
    let why = match wrong {
        Wrong::NameMissing => t("api.thread_panel_name_required"),
        Wrong::TitleMissing => t("api.thread_panel_title_required"),
        Wrong::NoButton => t("api.thread_panel_buttons_required"),
        Wrong::TooManyButtons => tf("api.thread_panel_buttons_too_many", &[MOST_BUTTONS]).into(),
        Wrong::ButtonLabelMissing => t("api.thread_panel_button_label_required"),
        Wrong::TooManyQuestions => t("api.thread_panel_fields_too_many"),
        Wrong::QuestionLabelMissing => t("api.thread_panel_field_label_required"),
        Wrong::ForumChannelMissing => t("api.thread_panel_forum_channel_required"),
        Wrong::ImageAddress => t("api.thread_panel_image_url_invalid"),
    };
    refused(&why)
}

/// Whether the channels aimed at exist on the server and take that kind of
/// thread: private threads only exist in text channels.
fn check_channels(server: Option<&Server>, channel_id: &str, panel: &Panel) -> Result<(), Failure> {
    if !takes_text(kind_in(server, channel_id)) {
        return Err(refused(&t("api.thread_panel_channel_invalid")));
    }
    if let Some(log_channel) = &panel.log_channel_id
        && !takes_text(kind_in(server, log_channel))
    {
        return Err(refused(&t("api.thread_panel_log_channel_invalid")));
    }
    check_aims(server, Some(channel_id), &panel.aims)
}

fn kind_in(server: Option<&Server>, id: &str) -> Option<u8> {
    let channels = server.map(|server| server.channels.as_slice());
    let channel = channels.and_then(|channels| channels.iter().find(|one| one.id == id));
    channel.map(|channel| channel.kind)
}

fn takes_text(kind: Option<u8>) -> bool {
    matches!(kind, Some(kind::TEXT | kind::ANNOUNCEMENT))
}

/// The same for the buttons alone. `panel_channel`: `None` while it may still change,
/// which leaves out those that follow it.
fn check_aims(
    server: Option<&Server>,
    panel_channel: Option<&str>,
    aims: &[Aim],
) -> Result<(), Failure> {
    for Aim {
        label,
        target,
        channel_id: own_channel,
    } in aims
    {
        let Some(aimed) = own_channel.as_deref().or(panel_channel) else {
            continue;
        };
        let aimed = kind_in(server, aimed);
        let key = match *target {
            "forum" if !matches!(aimed, Some(kind::FORUM | kind::MEDIA)) => {
                "api.thread_panel_button_needs_forum"
            }
            "public" if !takes_text(aimed) => "api.thread_panel_button_needs_text",
            "private" if aimed != Some(kind::TEXT) => "api.thread_panel_button_private_text_only",
            _ => continue,
        };
        return Err(refused(&tf(key, &[label])));
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownThreadPanel<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub message_id: Option<&'a str>,
    pub name: &'a str,
    pub enabled: bool,
    pub title: &'a str,
    pub description: &'a str,
    pub color: &'a str,
    pub image_url: Option<&'a str>,
    pub log_channel_id: Option<&'a str>,
    pub buttons: &'a Value,
    pub created_at: String,
    pub updated_at: String,
    pub stats: ShownThreadPanelStats,
}

#[derive(Default, Serialize)]
pub struct ShownThreadPanelStats {
    pub total: i64,
    pub open: i64,
}

fn shown(panel: &Model, stats: ShownThreadPanelStats) -> ShownThreadPanel<'_> {
    ShownThreadPanel {
        id: &panel.id,
        guild_id: &panel.guild_id,
        channel_id: &panel.channel_id,
        message_id: panel.message_id.as_deref(),
        name: &panel.name,
        enabled: panel.enabled,
        title: &panel.title,
        description: &panel.description,
        color: &panel.color,
        image_url: panel.image_url.as_deref(),
        log_channel_id: panel.log_channel_id.as_deref(),
        buttons: &panel.buttons,
        created_at: iso_date(&panel.created_at),
        updated_at: iso_date(&panel.updated_at),
        stats,
    }
}

pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Writing).await?;
    let guild_id = member.guild_id.as_str();

    let channel_id = body.get("channelId").and_then(Value::as_str);
    let channel_id = channel_id.unwrap_or_default();
    let sent = panel_in(&body).map_err(refusal_message)?;
    let server = server::server(guild_id).await?;
    check_channels((*server).as_ref(), channel_id, &sent)?;

    let transaction = db.begin().await?;
    hold_server(&transaction, guild_id).await?;
    let kept = search!(Entity => GuildId eq guild_id)
        .into_select()
        .count(&transaction)
        .await?;
    if kept >= MOST_PER_SERVER {
        return Err(refused(&tf("api.thread_panel_limit", &[MOST_PER_SERVER])));
    }
    let panel = ActiveModel {
        guild_id: Set(guild_id.to_string()),
        channel_id: Set(channel_id.to_string()),
        name: Set(sent.name),
        enabled: Set(sent.enabled),
        title: Set(sent.title),
        description: Set(sent.description),
        color: Set(sent.colour),
        image_url: Set(sent.image_url),
        log_channel_id: Set(sent.log_channel_id),
        buttons: Set(sent.buttons),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;

    let entry = journal::Entry {
        module: JOURNAL,
        action: "Création d’un panneau de discussion",
        details: &format!("« {} » dans le salon {}.", panel.name, panel.channel_id),
        kind: "Manuel",
        channel_id: Some(&panel.channel_id),
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    // Nobody opened a thread from it yet.
    let shown = shown(&panel, ShownThreadPanelStats::default());
    Ok(Json(json!({ "ok": true, "panel": shown })).into_response())
}
