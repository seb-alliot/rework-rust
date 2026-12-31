//! The two menus of a message: what was said from it on, or just before it
//! (`messageTranscript.ts`).
use runique::prelude::*;

use super::{generated::kept, is_of_staff, reading, text_channel};
use base_discord::requests::messages::Message;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds::{failure, success},
    sending::calls::CommandCall,
};
use guild_tickets::cycle::NotDone;

/// As the TypeScript bot registers them.
pub const FROM_HERE: &str = "Transcribe from this message";
pub const WITH_CONTEXT: &str = "Transcribe with context";

const MOST_AFTER: usize = 1000;
/// The message itself among them.
const IN_CONTEXT: usize = 50;

/// Which messages are kept, and the texts that tell it.
struct Menu {
    is_from_here: bool,
    title: &'static str,
    told: &'static str,
    failed_title: &'static str,
    failed: &'static str,
}

pub async fn from_here(call: &CommandCall) -> Result<(), Failed> {
    const MENU: Menu = Menu {
        is_from_here: true,
        title: "b2_transcript_from_title",
        told: "b2_transcript_from_desc",
        failed_title: "b2_transcript_error_title",
        failed: "b2_transcript_error_desc",
    };
    answer(call, &MENU).await
}

pub async fn with_context(call: &CommandCall) -> Result<(), Failed> {
    const MENU: Menu = Menu {
        is_from_here: false,
        title: "x1_msgtranscript_ctx_title",
        told: "x1_msgtranscript_ctx_desc",
        failed_title: "x1_msgtranscript_err_title",
        failed: "x1_msgtranscript_err_desc",
    };
    answer(call, &MENU).await
}

async fn answer(call: &CommandCall, menu: &Menu) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let lang = call.lang;
    let refused = |name: &str| Message::text(format!("❌ {}", said(lang, name)));
    let Some(guild_id) = call.guild_id.as_deref() else {
        let refusal = refused("b2_transcript_guild_only");
        return call.edit_answer(&refusal).await;
    };
    if !is_of_staff(call, guild_id).await? {
        let refusal = refused("b2_transcript_no_permission");
        return call.edit_answer(&refusal).await;
    }
    let message = match written(call, guild_id, menu).await {
        Ok(Some((count, link))) => {
            let values = [("count", count.as_str()), ("link", link.as_str())];
            let told = said_with(lang, menu.told, &values);
            Message::embed(success(lang, &said(lang, menu.title), told).await)
        }
        Ok(None) => refused("b2_transcript_text_only"),
        Err(why) => {
            tracing::error!(%why, guild_id, "transcription depuis un message non générée");
            let title = said(lang, menu.failed_title);
            Message::embed(failure(lang, &title, said(lang, menu.failed)).await)
        }
    };
    call.edit_answer(&message).await
}

/// `None` outside of a text channel.
async fn written(
    call: &CommandCall,
    guild_id: &str,
    menu: &Menu,
) -> Result<Option<(String, String)>, NotDone> {
    let Some(channel) = text_channel(call).await? else {
        return Ok(None);
    };
    let target = call.target_message();
    let target = target.ok_or_else(|| NotDone::Failed("message choisi illisible".to_string()))?;
    let id = target.id.get();
    let messages = if menu.is_from_here {
        reading::from(&channel.id, id, None, Some(MOST_AFTER)).await?
    } else {
        reading::up_to(&channel.id, Some(id), IN_CONTEXT).await?
    };
    kept(&call.engine.db, &channel, guild_id, &messages)
        .await
        .map(Some)
}
