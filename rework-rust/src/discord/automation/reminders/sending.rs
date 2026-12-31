//! Sending the reminders whose time has come: in the channel chosen, else in private.
use runique::prelude::*;

use super::snooze;
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Embed, Mentions, Message, components::Component},
    server_content::channels,
};
use discord_shared::{
    checks::failures::Failed, language::said, sending::deliver_once::Delivery, server::servers,
};
use entities_team::staff_reminder as reminder;
use guild_core::{language, network::data_server, user::access::staffed};
use guild_planning_reminders::{
    due,
    linked::{Linked, LinkedItems, LinkedKind},
};
use member_notifications::{
    kinds::REMINDER,
    sending::{Notice, Severity, Ways, send_or_why},
};

const YELLOW: u32 = 0xfee75c;

pub async fn send_due(engine: &AEngine) -> Result<(), Failed> {
    let (db, now) = (&engine.db, now());
    let reminders = due::due(db, now).await?;
    let linked = LinkedItems::of(db, &reminders).await?;
    for reminder in &reminders {
        if !servers::is_still_served(&reminder.guild_id).await {
            continue;
        }
        let delivery = Delivery {
            label: &format!("rappel {}", reminder.id),
            due_at: reminder.target_time,
            now,
        };
        let claim = due::claim(db, reminder, now);
        let send = send(db, reminder, linked.about(reminder));
        delivery.make(claim, send, due::release(db, reminder)).await;
    }
    Ok(())
}

/// Fails when the member got nothing.
async fn send(
    db: &ADb,
    reminder: &reminder::Model,
    linked: Option<Linked<'_>>,
) -> Result<(), Failed> {
    let lang = language::spoken_on(db, &reminder.guild_id).await;
    let linked = linked.map(|linked| {
        let name = match linked.kind {
            LinkedKind::Task => "x9_reminder_linked_task",
            LinkedKind::Call => "x9_reminder_linked_call",
            LinkedKind::Meeting => "x9_reminder_linked_meeting",
        };
        let description = match linked.description {
            Some(description) => description.to_string(),
            None => said(lang, "x9_reminder_no_description"),
        };
        let value = format!("**{}**\n{description}", linked.title);
        (said(lang, name), value)
    });
    if let Some(channel_id) = &reminder.channel_id
        && post(db, reminder, channel_id, linked.as_ref(), lang).await
    {
        return Ok(());
    }

    let mut message = reminder.message.clone();
    if let Some((name, value)) = &linked {
        message.push_str(&format!("\n\n**{name}**\n{value}"));
    }
    let title = said(lang, "x9_reminder_notify_title");
    let (guild_id, user_id) = (reminder.guild_id.as_str(), reminder.user_id.as_str());
    let notice = Notice {
        guild_id,
        user_id,
        kind: &REMINDER,
        title: &title,
        message: &message,
        severity: Severity::Warning,
        link: None,
        actor_id: None,
        data: None,
    };
    let ways = Ways {
        buttons: snooze::dm_buttons(&reminder.id, lang),
        ..Ways::default()
    };
    let Err(refusal) = send_or_why(db, notice, ways).await? else {
        return Ok(());
    };
    // Somebody of the staff finds it in their notifications of the dashboard.
    if staffed(db, user_id, &[guild_id]).await?.is_empty() {
        return Err(refusal.into());
    }
    Ok(())
}

/// `false` when the channel is gone or refuses the message: it then leaves in private.
async fn post(
    db: &ADb,
    reminder: &reminder::Model,
    channel_id: &str,
    linked: Option<&(String, String)>,
    lang: Lang,
) -> bool {
    if !is_open(db, reminder, channel_id).await {
        return false;
    }
    let embed = Embed {
        title: said(lang, "x9_reminder_title"),
        description: Some(reminder.message.clone()),
        color: YELLOW,
        fields: linked
            .map(|(name, value)| (name.clone(), value.clone(), false))
            .into_iter()
            .collect(),
        ..Embed::default()
    };
    let user_id = &reminder.user_id;
    let message = Message {
        content: Some(format!("🔔 <@{user_id}>")),
        ..Message::embed(embed)
    }
    .with_components(vec![Component::buttons(snooze::buttons(
        &reminder.id,
        lang,
    ))])
    .notifying(Mentions::of_member(user_id));
    match messages::post_or_why(channel_id, &message).await {
        Ok(_) => true,
        Err(refusal) => {
            let (why, id) = (refusal.in_full(), &reminder.id);
            tracing::warn!(why, id, channel_id, "salon fermé au rappel, message privé");
            false
        }
    }
}

/// Whether the channel takes messages, and is of the server of the reminder or of its
/// network, whose servers keep their reminders together under the main one.
async fn is_open(db: &ADb, reminder: &reminder::Model, channel_id: &str) -> bool {
    let Ok(Some(channel)) = channels::read(channel_id).await else {
        return false;
    };
    let Some(owner) = channel.guild_id.as_deref() else {
        return false;
    };
    channel.takes_messages()
        && servers::is_served_here(owner)
        && (owner == reminder.guild_id || data_server(db, owner).await == reminder.guild_id)
}
