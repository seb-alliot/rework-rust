//! `/reminder list` and `/reminder delete`: the member's own, on this server.
use runique::{
    chrono::TimeZone,
    prelude::{ADb, DbErr, Lang, tracing},
};

use super::rhythm_after;
use base_discord::requests::messages::{Embed, Message};
use base_writing::sent_values::{cut_text, length};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds::{failure, success},
    sending::calls::{Call, CommandCall, Suggestion},
};
use entities_team::staff_reminder as reminder;
use guild_planning_reminders::{
    linked::{Linked, LinkedItems, LinkedKind},
    repeat::{Repeat, zone_on},
    saving::{self, short_id, waiting},
};

const GREEN: u32 = 0x57f287;
/// Of the 4000 characters of a message, what its title and its last line leave.
const LONGEST_LIST: usize = 3800;
const LONGEST_MESSAGE: usize = 70;
/// Discord refuses a longer list whole.
const MOST_SUGGESTED: usize = 25;

pub async fn show(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let lang = call.lang;
    let lines = match lines(&call.engine.db, guild_id, &call.user_id, lang).await {
        Ok(lines) => lines,
        Err(error) => {
            tracing::error!(%error, "rappels illisibles");
            return tell_failure(call, said(lang, "c6_rappel_list_error")).await;
        }
    };
    if lines.is_empty() {
        let none = said(lang, "c6_rappel_none");
        return call.edit_answer(&Message::text(none)).await;
    }
    let embed = Embed {
        title: said(lang, "c6_rappel_list_title"),
        description: Some(what_fits(&lines, lang)),
        color: GREEN,
        ..Embed::default()
    };
    call.edit_answer(&Message::embed(embed)).await
}

async fn lines(db: &ADb, guild_id: &str, user_id: &str, lang: Lang) -> Result<Vec<String>, DbErr> {
    let reminders = waiting(db, guild_id, user_id).await?;
    let linked = LinkedItems::of(db, &reminders).await?;
    let lines = reminders
        .iter()
        .map(|reminder| line(reminder, linked.about(reminder), lang));
    Ok(lines.collect())
}

fn line(reminder: &reminder::Model, linked: Option<Linked<'_>>, lang: Lang) -> String {
    let repeat = reminder.repeat.as_deref().and_then(Repeat::named);
    let at = reminder.target_time.and_utc().timestamp();
    let place = match &reminder.channel_id {
        Some(channel_id) => format!("<#{channel_id}>"),
        None => said(lang, "c6_rappel_dm_short"),
    };
    let about = linked.map_or_else(String::new, |linked| {
        let name = match linked.kind {
            LinkedKind::Task => "c6_rappel_linked_task",
            LinkedKind::Call => "c6_rappel_linked_call",
            LinkedKind::Meeting => "c6_rappel_linked_meeting",
        };
        format!(" ({})", said_with(lang, name, &[("title", linked.title)]))
    });
    format!(
        "• `{}` · **{}** · <t:{at}:R>{} · {}: {place}{about}",
        short_id(&reminder.id),
        reminder.message,
        rhythm_after(repeat, lang),
        said(lang, "c6_rappel_channel_label"),
    )
}

/// The first lines, whole, then how many more there are.
fn what_fits(lines: &[String], lang: Lang) -> String {
    let mut room = LONGEST_LIST;
    let fitting = lines.iter().take_while(|line| {
        let left = room.checked_sub(length(line) + 1);
        room = left.unwrap_or(0);
        left.is_some()
    });
    let mut shown: Vec<&str> = fitting.map(String::as_str).collect();
    // A message written on the dashboard may fill it all by itself.
    if shown.is_empty() {
        shown.extend(lines.first().map(|line| cut_text(line, LONGEST_LIST)));
    }
    let hidden = lines.len() - shown.len();
    let mut list = shown.join("\n");
    if hidden > 0 {
        let more = said_with(lang, "ntf_more", &[("count", &hidden.to_string())]);
        list.push('\n');
        list.push_str(&more);
    }
    list
}

pub async fn remove(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let (db, lang) = (&call.engine.db, call.lang);
    let typed = call.text("id").unwrap_or_default().trim();
    match remove_named(db, guild_id, &call.user_id, typed).await {
        Ok(true) => {
            let title = said(lang, "c6_rappel_deleted_title");
            let embed = success(lang, &title, said(lang, "c6_rappel_deleted_desc")).await;
            call.edit_answer(&Message::embed(embed)).await
        }
        Ok(false) => {
            let why = lang.get("api.reminder_not_found").into_owned();
            tell_failure(call, why).await
        }
        Err(error) => {
            tracing::error!(%error, "rappel non supprimé");
            tell_failure(call, said(lang, "c6_rappel_delete_error")).await
        }
    }
}

/// By its identifier, or by what the list shows of it when no other one shows the same.
async fn remove_named(db: &ADb, guild_id: &str, user_id: &str, typed: &str) -> Result<bool, DbErr> {
    if saving::remove(db, guild_id, user_id, typed).await? {
        return Ok(true);
    }
    let waiting = waiting(db, guild_id, user_id).await?;
    let mut named = waiting
        .iter()
        .filter(|reminder| short_id(&reminder.id) == typed);
    let (Some(found), None) = (named.next(), named.next()) else {
        return Ok(false);
    };
    saving::remove(db, guild_id, user_id, &found.id).await
}

async fn tell_failure(call: &Call, why: String) -> Result<(), Failed> {
    let title = said(call.lang, "c6_rappel_error_title");
    let embed = failure(call.lang, &title, why).await;
    call.edit_answer(&Message::embed(embed)).await
}

/// Those whose message holds `typed`, with their time on the clocks of the server.
pub async fn matching(call: &Call, guild_id: &str, typed: &str) -> Result<Vec<Suggestion>, Failed> {
    let db = &call.engine.db;
    let typed = typed.to_lowercase();
    let waiting = waiting(db, guild_id, &call.user_id).await?;
    let zone = zone_on(db, guild_id).await?;
    let form = match call.lang {
        Lang::Fr => "%d/%m %H:%M",
        _ => "%m/%d, %I:%M %p",
    };
    let matching = waiting
        .iter()
        .filter(|reminder| reminder.message.to_lowercase().contains(&typed));
    let suggestions = matching.take(MOST_SUGGESTED).map(|reminder| {
        let at = zone.from_utc_datetime(&reminder.target_time).format(form);
        let message = cut_text(&reminder.message, LONGEST_MESSAGE);
        Suggestion {
            name: format!("⏰ [{at}] {message}"),
            value: reminder.id.clone(),
        }
    });
    Ok(suggestions.collect())
}
