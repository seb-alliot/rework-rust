//! Telling of a mention removed: in its channel, in the journals, and in the record of its
//! author when the server warns for it.
// Bot: autoModService.ts, `triggerGhostPingAlert`.
use runique::{aliases::ADb, prelude::tracing};

use super::{
    How,
    recent_mentions::{Mentioning, Targets},
};
use crate::{
    admin_lock::notices::{field, red},
    failed,
};
use base_discord::{
    requests::messages::{Mentions, Message, Page, history, post},
    server_content::server::Server,
};
use base_writing::sent_values::cut_text;
use discord_shared::failures::Failed;
use guild_core::{
    language,
    staff_server::{self, Alert},
};
use guild_discord_logs::event_channel::publish;
use guild_moderation::{
    applied_sanctions::{
        Person, Source,
        by_filter::{self, Chosen},
    },
    bot_texts::said,
};

/// The event of the journals.
const EVENT: &str = "automod_ghost_ping";
const WARN: &str = "WARN";
const USUAL_ACTION: &str = "ALERT";
/// Discord gives no more at once.
const MOST_AFTER: u8 = 100;
/// Leaves room for the sentence around, in the two thousand signs of a message.
const LONGEST_LIST: usize = 1700;

pub async fn raise(
    db: &ADb,
    server: &Server,
    message: &Mentioning,
    mut gone: Targets,
    how: How,
    action: &str,
) -> Result<(), Failed> {
    forget_who_saw(message, &mut gone).await;
    if gone.is_empty() {
        return Ok(());
    }
    let action = if action.is_empty() {
        USUAL_ACTION
    } else {
        action
    };
    let guild_id = server.id();
    let (channel_id, author_id) = (message.channel_id.as_str(), message.author_id.as_str());
    let names = names_of(server, &gone);
    let lang = language::spoken_on(db, guild_id).await;
    let text = |key: &str| said(lang, &format!("y2_am_{key}"), &[]);
    let (reason, alert, kind) = match how {
        How::Edited => ("ghost_reason_edit", "y2_am_ghost_alert_edit", "type_edit"),
        How::Deleted => (
            "ghost_reason_delete",
            "y2_am_ghost_alert_delete",
            "type_delete",
        ),
    };

    let values = [
        ("userId", author_id),
        ("targets", cut_text(&names, LONGEST_LIST)),
    ];
    // The author alone is notified: naming everyone here would do it a second time.
    let alert = Message::text(said(lang, alert, &values));
    let alert = alert.notifying(Mentions::of_member(author_id));
    if let Err(error) = post(channel_id, &alert).await {
        tracing::warn!(%error, guild_id, channel_id, "ghost ping non signalé dans son salon");
    }

    let values = [("channelId", channel_id)];
    let description = said(lang, "y2_am_ghost_desc", &values);
    let author = format!("{} (<@{author_id}>)", message.author_tag);
    let targets = if names.is_empty() {
        text("unknown_plural")
    } else {
        names
    };
    let mut embed = red(text("ghost_title"), Some(description));
    embed.fields = vec![
        field(text("field_user"), &author, true),
        field(text("field_targets"), &targets, true),
        field(text("field_action"), action, true),
        field(text("field_type"), &text(kind), true),
    ];
    if !message.content.is_empty() {
        let original = field(text("field_original"), &message.content, false);
        embed.fields.push(original);
    }
    publish(db, guild_id, EVENT, None, Message::embed(embed.clone())).await;
    staff_server::tell(db, guild_id, Alert::Moderation, embed).await;

    if action == WARN {
        let target = Person::new(author_id, message.author_tag.as_str());
        let chosen = Chosen {
            action: WARN,
            duration_min: None,
            source: Source::Manual,
        };
        by_filter::give(db, guild_id, (&target, None), chosen, &text(reason))
            .await
            .map_err(failed)?;
    }
    Ok(())
}

/// Who wrote in the channel after the mention saw it.
async fn forget_who_saw(message: &Mentioning, gone: &mut Targets) {
    if gone.users.is_empty() {
        return;
    }
    match history(&message.channel_id, MOST_AFTER, Page::After(&message.id)).await {
        Ok(after) => gone
            .users
            .retain(|(id, _)| !after.iter().any(|posted| posted.author.id == *id)),
        Err(error) => {
            tracing::debug!(%error, channel_id = message.channel_id, "suite du salon illisible");
        }
    }
}

/// Their names, which notify nobody again.
fn names_of(server: &Server, gone: &Targets) -> String {
    let users = gone.users.iter().map(|(_, name)| format!("**{name}**"));
    let roles = server.roles.iter();
    let roles = roles.filter(|role| gone.role_ids.contains(&role.id));
    let roles = roles.map(|role| format!("**@{}**", role.name));
    let everyone = gone.everyone.then(|| "**@everyone / @here**".to_string());
    let names: Vec<String> = users.chain(roles).chain(everyone).collect();
    names.join(", ")
}
