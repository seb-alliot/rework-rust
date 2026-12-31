//! The name, the state and the tags of the thread itself.
use super::{Asked, Outcome};
use crate::{auto_threads::server_with, thread_panels::MOST_TAGS};
use base_discord::{DiscordError, Refusal, requests::messages, server_content::server::kind};
use base_writing::sent_values::cut_text;
use discord_shared::checks::failures::Failed;
use guild_channels::threads::thread_panels::{
    applied::PanelButton,
    on_discord::{self, Change, ThreadNow},
    opened,
};

const LONGEST_NAME: usize = 100;
/// Six hours, the longest Discord takes.
const LONGEST_DELAY: i64 = 21_600;

async fn change(asked: &Asked<'_>, change: Change<'_>) -> Result<(), Failed> {
    on_discord::change(asked.here.thread_id, &change, &asked.reason).await?;
    Ok(())
}

/// The row follows once Discord accepted.
async fn note_closed(asked: &Asked<'_>, is_closed: bool) -> Result<(), Failed> {
    let db = &asked.here.call.engine.db;
    opened::note_closed(db, &[asked.here.thread_id], is_closed).await?;
    Ok(())
}

pub async fn rename(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let sent = values.first().map_or("", String::as_str);
    let words: Vec<&str> = sent.split_whitespace().collect();
    let name = words.join(" ");
    let name = cut_text(&name, LONGEST_NAME);
    if name.is_empty() {
        return Ok(asked.refuses("Donne un nom au fil.", "Give the thread a name."));
    }
    let renamed = Change {
        name: Some(name),
        ..Change::default()
    };
    change(asked, renamed).await?;
    Ok(Outcome::done(asked.says(
        format!("Fil renommé en **{name}**."),
        format!("Thread renamed to **{name}**."),
    )))
}

pub async fn close(asked: &Asked<'_>) -> Result<Outcome, Failed> {
    archive(asked, true).await?;
    Ok(Outcome::done(asked.says(
        "Fil fermé. Un message ou « Rouvrir » le relance.",
        "Thread closed. A message or “Reopen” brings it back.",
    )))
}

pub async fn reopen(asked: &Asked<'_>) -> Result<Outcome, Failed> {
    archive(asked, false).await?;
    Ok(Outcome::done(
        asked.says("Fil rouvert.", "Thread reopened."),
    ))
}

async fn archive(asked: &Asked<'_>, is_archived: bool) -> Result<(), Failed> {
    let archived = Change {
        is_archived: Some(is_archived),
        ..Change::default()
    };
    change(asked, archived).await?;
    note_closed(asked, is_archived).await
}

pub async fn lock(asked: &Asked<'_>, is_locked: bool) -> Result<Outcome, Failed> {
    let locked = Change {
        is_locked: Some(is_locked),
        ..Change::default()
    };
    change(asked, locked).await?;
    Ok(Outcome::done(if is_locked {
        asked.says(
            "Fil verrouillé : seuls les modérateurs peuvent encore y écrire.",
            "Thread locked: only moderators can still post.",
        )
    } else {
        asked.says("Fil déverrouillé.", "Thread unlocked.")
    }))
}

pub async fn slow_down(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let seconds: i64 = values.first().map_or(0, |sent| sent.parse().unwrap_or(0));
    let seconds = seconds.clamp(0, LONGEST_DELAY);
    let slowed = Change {
        rate_limit_per_user: Some(seconds),
        ..Change::default()
    };
    change(asked, slowed).await?;
    Ok(Outcome::done(if seconds > 0 {
        asked.says(
            format!("Mode lent : un message toutes les {seconds} s."),
            format!("Slowmode: one message every {seconds}s."),
        )
    } else {
        asked.says("Mode lent coupé.", "Slowmode off.")
    }))
}

pub async fn pin(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let thread_id = asked.here.thread_id;
    let sent = values.first().map_or("", String::as_str);
    let found = match message_in(sent) {
        Some(id) => messages::read(thread_id, id).await.map_err(Refusal::from)?,
        None => None,
    };
    let Some(message) = found else {
        return Ok(asked.refuses(
            "Message introuvable dans ce fil : colle son lien ou son identifiant.",
            "Message not found in this thread: paste its link or ID.",
        ));
    };
    let pinned = messages::pin(thread_id, &message.id, &asked.reason).await;
    pinned.map_err(Refusal::from)?;
    Ok(Outcome::done(
        asked.says("Message épinglé.", "Message pinned."),
    ))
}

/// The last identifier written in a link, or the identifier alone.
fn message_in(sent: &str) -> Option<&str> {
    let mut numbers = sent.split(|letter: char| !letter.is_ascii_digit());
    numbers.rfind(|number| (17..=20).contains(&number.len()))
}

/// The button and the tags of a forum post; `None` for any other thread.
async fn post<'a>(asked: &Asked<'a>) -> Result<Option<(&'a PanelButton, ThreadNow)>, Failed> {
    let here = asked.here;
    let parent_id = &here.record.parent_id;
    let server = server_with(here.guild_id, parent_id).await;
    let server = server.map_err(Refusal::from)?;
    let parent = (*server)
        .as_ref()
        .and_then(|server| server.channel(parent_id));
    let is_forum = parent.is_some_and(|parent| matches!(parent.kind, kind::FORUM | kind::MEDIA));
    let Some(button) = asked.button.filter(|_| is_forum) else {
        return Ok(None);
    };
    let thread = on_discord::read(here.thread_id).await;
    let thread = thread.map_err(Refusal::from)?;
    let thread = thread.ok_or_else(|| Refusal::from(DiscordError::Refused(404)))?;
    Ok(Some((button, thread)))
}

fn posts_only(asked: &Asked<'_>) -> Outcome {
    asked.refuses("Réservé aux posts de forum.", "Forum posts only.")
}

pub async fn change_tags(asked: &Asked<'_>, values: &[String]) -> Result<Outcome, Failed> {
    let Some((button, thread)) = post(asked).await? else {
        return Ok(posts_only(asked));
    };
    let choices = &button.forum_choice_tag_ids;
    let kept = thread.applied_tags.iter();
    let kept = kept.filter(|id| !choices.contains(id));
    let chosen = values.iter().filter(|id| choices.contains(id));
    let mut tags: Vec<&str> = Vec::new();
    for id in kept.chain(chosen) {
        if !tags.contains(&id.as_str()) {
            tags.push(id);
        }
    }
    tags.truncate(MOST_TAGS);
    let tagged = Change {
        applied_tags: Some(tags),
        ..Change::default()
    };
    change(asked, tagged).await?;
    Ok(Outcome::done(
        asked.says("Tags mis à jour.", "Tags updated."),
    ))
}

pub async fn resolve(asked: &Asked<'_>) -> Result<Outcome, Failed> {
    let Some((button, thread)) = post(asked).await? else {
        return Ok(posts_only(asked));
    };
    let applied = &thread.applied_tags;
    let missing = button.resolved_tag_id.as_ref();
    // First: without room left, it is the last tag that goes.
    let tags = missing.filter(|id| !applied.contains(id)).map(|resolved| {
        let tags = std::iter::once(resolved).chain(applied);
        tags.map(String::as_str).take(MOST_TAGS).collect()
    });
    let resolved = Change {
        applied_tags: tags,
        is_archived: Some(true),
        ..Change::default()
    };
    change(asked, resolved).await?;
    note_closed(asked, true).await?;
    Ok(Outcome::done(asked.says(
        "Post marqué résolu et fermé.",
        "Post marked resolved and closed.",
    )))
}
