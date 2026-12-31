//! `/say`: the bot writes what a member of the staff typed
//! (`apps/bot/src/commands/fun/say.ts`).
use runique::prelude::tracing;
use twilight_model::{channel::ChannelType, guild::Permissions};

use base_database::db::now;
use base_discord::{
    requests::messages::{self, Embed, Mentions, Message},
    server_content::server::{self, kind},
};
use base_writing::{format::iso_date, sent_values::length};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::CommandCall,
};

/// What Discord takes in a message of text alone.
const LONGEST_TEXT: usize = 2000;
const USUAL_COLOR: u32 = 0x5865f2;

/// Where it is written, and what its author may do there.
struct Target {
    channel_id: String,
    allowed: Permissions,
}

pub async fn say(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return refuse(call, "b2_err_title", "b2_guild_only").await;
    };
    const INVALID: &str = "b2_say_invalid_channel_title";
    let Some(target) = target_of(call, guild_id).await? else {
        return refuse(call, INVALID, "b2_say_invalid_channel_desc").await;
    };
    // The bot writes for its author, who gets no more rights by it.
    let to_write = Permissions::VIEW_CHANNEL | Permissions::SEND_MESSAGES;
    if !target.allowed.contains(to_write) {
        return refuse(call, INVALID, "x1_say_cannot_write").await;
    }

    let channel_id = target.channel_id.as_str();
    let message = written(call, target.allowed);
    if let Err(refusal) = messages::post_or_why(channel_id, &message).await {
        let why = refusal.in_full();
        tracing::warn!(%why, guild_id, channel_id, "message de /say non envoyé");
        return refuse(call, "b2_err_title", "b2_say_error").await;
    }
    let channel = format!("<#{channel_id}>");
    let details = said_with(call.lang, "b2_say_sent_desc", &[("channel", &channel)]);
    let title = said(call.lang, "b2_say_sent_title");
    let embed = embeds::success(call.lang, &title, details).await;
    call.answer_privately(&Message::embed(embed)).await
}

/// The channel chosen, else the one it is typed in. `None` for one that isn't of text.
async fn target_of(call: &CommandCall, guild_id: &str) -> Result<Option<Target>, Failed> {
    if let Some(channel) = call.channel("salon") {
        return Ok((channel.kind == ChannelType::GuildText).then(|| Target {
            channel_id: channel.id.to_string(),
            allowed: channel.permissions,
        }));
    }
    let server = server::server(guild_id).await?;
    let here = call.channel_ids.first().zip((*server).as_ref());
    let here = here.and_then(|(id, server)| server.channel(id));
    let member = call.member.as_ref();
    Ok(here
        .filter(|channel| channel.kind == kind::TEXT)
        .map(|channel| Target {
            channel_id: channel.id.clone(),
            allowed: member
                .and_then(|member| member.permissions)
                .unwrap_or(Permissions::empty()),
        }))
}

/// An embed for a title, a color, an anonymous author or a long text; else the text alone.
fn written(call: &CommandCall, allowed: Permissions) -> Message {
    let text = call.text("message").unwrap_or_default();
    let (title, color) = (call.text("titre"), call.text("couleur"));
    let is_anonymous = call.boolean("anonyme").unwrap_or(false);
    let is_plain = title.is_none() && color.is_none() && !is_anonymous;
    if is_plain && length(text) <= LONGEST_TEXT {
        let mentions = if allowed.contains(Permissions::MENTION_EVERYONE) {
            Mentions::AsWritten
        } else {
            Mentions::Members
        };
        return Message::text(text).notifying(mentions);
    }
    let user = &call.user;
    let author = user.global_name.as_deref().unwrap_or(&user.name);
    // Bot: notified the members named, only when its author couldn't mention everyone.
    Message::embed(Embed {
        title: title.unwrap_or_default().to_string(),
        description: Some(text.to_string()),
        color: color.map_or(USUAL_COLOR, color_of),
        footer: (!is_anonymous).then(|| said_with(call.lang, "b2_say_footer", &[("user", author)])),
        timestamp: iso_date(&now()),
        ..Embed::default()
    })
}

fn color_of(name: &str) -> u32 {
    match name {
        "green" => 0x57f287,
        "red" => 0xed4245,
        "yellow" => 0xfee75c,
        "purple" => 0x9b59b6,
        "dark" => 0x2b2d31,
        "white" => 0xffffff,
        _ => USUAL_COLOR,
    }
}

async fn refuse(call: &CommandCall, title: &str, details: &str) -> Result<(), Failed> {
    let (title, details) = (said(call.lang, title), said(call.lang, details));
    let embed = embeds::failure(call.lang, &title, details).await;
    call.answer_privately(&Message::embed(embed)).await
}
