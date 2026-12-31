//! `/snipe`: the messages of a channel just deleted or edited, on the servers that ask for
//! them to be remembered.
// Bot: snipe.ts.
pub mod asked;
pub mod heard;
mod kept_setting;
mod live;

use runique::prelude::{AEngine, Set};
use twilight_model::guild::Permissions;

use crate::{
    ink::{Ink, relative},
    rights::{has, refuse},
};
use base_database::db::create_or_change;
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_writing::{format::on_one_line, sent_values::shortened};
use discord_shared::{
    checks::failures::Failed,
    messages::deleted_messages::{KeptMessage, Kind, of_channel},
    screens::panels::SUCCESS,
    sending::calls::{CommandCall, ComponentCall},
};
use entities_servers::guild;

pub const ENABLE: &str = "modtools:cache:enable";

const WARNING: u32 = 0xfe_e75c;
const COLOR: u32 = 0x63_66f1;
const MOST_SHOWN: usize = 10;
const LONGEST_QUOTE: usize = 300;

pub async fn snipe(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let ink = Ink::of(call.lang).await;
    if !kept_setting::is_on(&call.engine, guild_id).await? {
        let may_enable = has(call, Permissions::MANAGE_GUILD);
        return call.answer_privately(&disabled(&ink, may_enable)).await;
    }

    let needed = Permissions::VIEW_CHANNEL | Permissions::READ_MESSAGE_HISTORY;
    let (channel_id, is_open) = match call.channel("channel") {
        Some(channel) => {
            let own = channel.permissions;
            let is_open = own.contains(Permissions::ADMINISTRATOR) || own.contains(needed);
            (Some(channel.id.get()), is_open)
        }
        None => {
            let here = call.channel_ids.first();
            (here.and_then(|id| id.parse().ok()), has(call, needed))
        }
    };
    let Some(channel_id) = channel_id.filter(|_| is_open) else {
        return refuse(call, "mt_snipe_no_access").await;
    };
    let kind = match call.text("type") {
        Some("edited") => Kind::Edited,
        _ => Kind::Deleted,
    };
    call.answer_privately(&drawn(&ink, channel_id, kind)).await
}

fn disabled(ink: &Ink, may_enable: bool) -> Message {
    let title = ink.say("mt_snipe_disabled_title", &[]);
    let mut text = format!("**{title}**\n{}", ink.say("mt_snipe_disabled_desc", &[]));
    if !may_enable {
        text.push('\n');
        text.push_str(&ink.say("mt_snipe_disabled_ask_admin", &[]));
    }
    let mut parts = vec![Component::text(text)];
    if may_enable {
        let label = ink.say("mt_snipe_enable_button", &[]);
        let enable = Button::new(Style::Primary, ENABLE, label);
        parts.push(Component::buttons(vec![enable]));
    }
    Message::components(vec![Component::container(Some(WARNING), parts)])
}

fn drawn(ink: &Ink, channel_id: u64, kind: Kind) -> Message {
    let channel = format!("<#{channel_id}>");
    let channel = [("channel", channel.as_str())];
    let title = match kind {
        Kind::Deleted => "mt_snipe_title_deleted",
        Kind::Edited => "mt_snipe_title_edited",
    };
    let title = format!("### {}", ink.say(title, &channel));
    let mut parts = vec![Component::text(title)];
    let messages = of_channel(channel_id, kind);
    if messages.is_empty() {
        parts.push(Component::text(ink.say("mt_snipe_empty", &channel)));
    }
    for message in messages.iter().take(MOST_SHOWN) {
        parts.push(Component::separator(true));
        parts.push(Component::text(entry(ink, message)));
    }
    let footer = ink.say("mt_snipe_footer", &[]);
    parts.push(Component::text(format!("-# {footer}")));
    Message::components(vec![Component::container(Some(COLOR), parts)])
}

fn entry(ink: &Ink, message: &KeptMessage) -> String {
    let files = match message.attachment_count {
        0 => String::new(),
        count => {
            let count = count.to_string();
            let files = ink.say("mt_snipe_attachments", &[("count", &count)]);
            format!(" · 📎 {files}")
        }
    };
    let words = quoted(&message.content);
    let words = match message.kind {
        Kind::Deleted => words,
        Kind::Edited => {
            let previous = message.previous_content.as_deref();
            format!(
                "**{}**\n{}\n**{}**\n{words}",
                ink.say("mt_snipe_before", &[]),
                quoted(previous.unwrap_or_default()),
                ink.say("mt_snipe_after", &[]),
            )
        }
    };
    format!(
        "<@{}> (`{}`) · {}{files}\n{words}",
        message.author_id,
        message.author_tag,
        relative(message.at),
    )
}

/// On one line, for the list to stay readable.
fn quoted(words: &str) -> String {
    let words = shortened(&on_one_line(words), LONGEST_QUOTE);
    let words = if words.is_empty() { "-" } else { &words };
    format!("> {words}")
}

/// The button under the refusal of `/snipe`.
pub async fn enable(call: &ComponentCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    if !has(call, Permissions::MANAGE_GUILD) {
        return refuse(call, "mt_admin_only").await;
    }
    call.update_later().await?;
    turn_on(&call.engine, guild_id).await?;
    let ink = Ink::of(call.lang).await;
    let done = Component::text(ink.say("mt_snipe_enabled_done", &[]));
    let done = Component::container(Some(SUCCESS), vec![done]);
    call.edit_answer(&Message::components(vec![done])).await
}

async fn turn_on(engine: &AEngine, guild_id: &str) -> Result<(), Failed> {
    let changes = guild::ActiveModel {
        id: Set(guild_id.to_string()),
        message_cache_enabled: Set(true),
        ..Default::default()
    };
    create_or_change(&engine.db, changes, &[guild::Column::Id]).await?;
    forget_server_at_once(engine, guild_id).await;
    kept_setting::forget(guild_id);
    Ok(())
}
