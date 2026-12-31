//! `/reminder create`.
use runique::prelude::tracing;
use twilight_model::guild::Permissions;

use super::{planning, rhythm_after, tell};
use base_database::db::now;
use base_discord::{Refusal, requests::messages::Message};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds::{failure, success},
    sending::calls::CommandCall,
    written_time::{self, Delay},
};
use guild_planning_reminders::{
    repeat::{Repeat, zone_on},
    saving::{self, About, Asked, NotSaved},
};

const TO_WRITE: Permissions = Permissions::VIEW_CHANNEL.union(Permissions::SEND_MESSAGES);

pub async fn create(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let zone = zone_on(db, guild_id).await?;
    let now = now();
    let written = call.text("time").unwrap_or_default();
    let Some(target_time) = written_time::read(written, zone, now, Delay::Ahead) else {
        return tell(call, said(lang, "c6_rappel_invalid_time")).await;
    };
    if target_time <= now {
        return tell(call, said(lang, "c6_rappel_time_in_past")).await;
    }
    call.answer_later_privately().await?;

    // The bot will write there: the author must be able to. Discord gives what they may do
    // in the channel along with it.
    let channel = call.channel("channel");
    let may_write = channel.is_none_or(|channel| {
        let may = channel.permissions;
        may.contains(Permissions::ADMINISTRATOR) || may.contains(TO_WRITE)
    });
    if !may_write {
        let refusal = said(lang, "x1_rappel_cannot_write");
        return call.edit_answer(&Message::text(refusal)).await;
    }
    // The planning is the staff's: what anybody else writes there is left out.
    let about = match call.text("planning").filter(|item| !item.is_empty()) {
        Some(item) if planning::is_open_to(call, guild_id).await? => about(item),
        _ => About::default(),
    };
    let channel_id = channel.map(|channel| channel.id.to_string());
    let message = call.text("message").unwrap_or_default();
    let repeat = call.text("repeat").and_then(Repeat::named);
    let asked = Asked {
        guild_id,
        user_id: &call.user_id,
        channel_id: channel_id.as_deref(),
        message,
        target_time,
        repeat,
        about,
    };
    if let Err(why) = saving::save(db, asked).await {
        let title = said(lang, "c6_rappel_error_title");
        let why = said(lang, name_of(why));
        let embed = failure(lang, &title, why).await;
        return call.edit_answer(&Message::embed(embed)).await;
    }

    let at = target_time.and_utc().timestamp();
    let time = format!("<t:{at}:F> (<t:{at}:R>){}", rhythm_after(repeat, lang));
    let place = match &channel_id {
        Some(channel_id) => format!("<#{channel_id}>"),
        None => said(lang, "c6_rappel_dm"),
    };
    // The message last: what it holds isn't filled in.
    let values = [
        ("timeString", time.as_str()),
        ("targetDest", place.as_str()),
        ("message", message),
    ];
    let title = said(lang, "c6_rappel_created_title");
    let said = said_with(lang, "c6_rappel_created_desc", &values);
    let embed = success(lang, &title, said).await;
    call.edit_answer(&Message::embed(embed)).await
}

/// What was picked in the suggestions: `task:`, `call:` or `meeting:`, then the identifier.
fn about(item: &str) -> About<'_> {
    let mut parts = item.split(':');
    let kind = parts.next().unwrap_or_default();
    // An empty one is found in no planning, and refused as such.
    let id = Some(parts.next().unwrap_or_default());
    match kind {
        "task" => About {
            task_id: id,
            ..About::default()
        },
        "call" => About {
            call_id: id,
            ..About::default()
        },
        "meeting" => About {
            meeting_id: id,
            ..About::default()
        },
        _ => About::default(),
    }
}

/// The text that tells why nothing was saved.
fn name_of(why: NotSaved) -> &'static str {
    let failure = match why {
        NotSaved::UnknownChannel => return "x9_reminder_err_channel",
        NotSaved::UnknownInPlanning => return "x9_reminder_err_planning",
        NotSaved::Discord(error) => Failed::from(Refusal::from(error)),
        NotSaved::Database(error) => Failed::from(error),
    };
    tracing::error!(%failure, "rappel non créé");
    "c6_rappel_create_error"
}
