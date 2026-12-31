//! The form of a report once it is sent, and what its member is told.
// Bot: reportInteractions.ts, `handleReportFormSubmit`, `describeReportError`.
use runique::{prelude::tracing, translation::Lang};

use base_discord::{
    requests::messages::{self, Message},
    server_content::channels,
};
use base_writing::format::is_discord_id;
use discord_shared::{checks::failures::Failed, sending::calls::FormCall};
use guild_moderation::bot_texts::said;

use super::{
    ACTION, CATEGORY, PREVENTIVE, REASON, URGENT,
    new_report::{self, NewReport, NotSent, Sent},
};

pub async fn receive(call: &FormCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let mut ids = call.custom_id.split(':').skip(1);
    let Some(target_id) = ids.next().filter(|id| is_discord_id(id)) else {
        return Ok(());
    };
    let (channel_id, message_id) = (ids.next(), ids.next());
    let channel_id = channel_id.filter(|id| is_discord_id(id));
    let message_id = message_id.filter(|id| is_discord_id(id));
    call.answer_later_privately().await?;

    let chosen = |name: &str| {
        call.chosen(name)
            .and_then(|chosen| chosen.into_iter().next())
    };
    let action = chosen(ACTION);
    let place = channel_id.zip(message_id);
    let report = NewReport {
        target_id,
        reason: call.text(REASON).unwrap_or_default(),
        category: chosen(CATEGORY),
        is_urgent: action.as_deref() == Some(URGENT),
        is_preventive: action.as_deref() == Some(PREVENTIVE),
        place,
        content: match place {
            Some((channel_id, message_id)) => content_of(guild_id, channel_id, message_id).await,
            None => None,
        },
    };
    let told = match new_report::send(call, guild_id, report).await {
        Ok(sent) => thanks(&sent, call.lang),
        Err(why) => format!("❌ {}", refusal(why, call.lang)),
    };
    call.edit_answer(&Message::text(told)).await
}

/// What the message reported says, for the staff; `None` once it is gone.
async fn content_of(guild_id: &str, channel_id: &str, message_id: &str) -> Option<String> {
    let channel = channels::to_write_in(guild_id, channel_id).await.ok()??;
    let message = messages::read(&channel.id, message_id).await.ok()??;
    Some(message.content).filter(|content| !content.is_empty())
}

fn thanks(sent: &Sent, lang: Lang) -> String {
    let mut lines = vec![format!("✅ {}", said(lang, "b2_report_sent_desc", &[]))];
    if sent.has_joined {
        lines.push(said(lang, "rpi_sent_merged", &[]));
    }
    if sent.is_silenced {
        lines.push(said(lang, "rpi_sent_preventive", &[]));
    }
    lines.join("\n")
}

fn refusal(why: NotSent, lang: Lang) -> String {
    let key = match why {
        NotSent::Off => "b2_report_err_disabled",
        NotSent::NoChannel => "b2_report_err_no_channel",
        NotSent::Oneself => "b2_report_err_self",
        NotSent::Blocked => "rpi_err_blocked",
        NotSent::TooSoon { seconds } => {
            let seconds = seconds.to_string();
            return said(lang, "b2_report_err_cooldown", &[("sec", &seconds)]);
        }
        NotSent::Broken(error) => {
            tracing::error!(%error, "signalement non enregistré");
            "rpi_err_generic"
        }
    };
    said(lang, key, &[])
}
