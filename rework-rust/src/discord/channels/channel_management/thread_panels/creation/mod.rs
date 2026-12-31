//! The form of a button, sent: the thread it opens (`createPanelThread`).
mod thread;

use runique::prelude::tracing;

use super::{FORM, JOIN, either, journal, opening::opener, two_after};
use crate::auto_threads::server_with;
use base_discord::{
    Refusal,
    requests::messages::{
        self, Embed, Message,
        components::{Button, Component, Style},
    },
    server_content::server::Channel,
};
use discord_shared::{checks::failures::Failed, sending::calls::FormCall};
use guild_channels::threads::{
    thread_panels::{
        applied::{AppliedPanel, PanelButton, Target},
        opened,
        opening::refusal,
    },
    thread_rows::wait_for_turn,
};

/// Why a thread isn't opened, whoever asks.
enum NotOpened {
    ParentMissing,
    ParentInvalid,
    BotPermissions,
    Refused,
}

/// What the form asks for.
struct Wanted<'a> {
    call: &'a FormCall,
    guild_id: &'a str,
    panel: &'a AppliedPanel,
    button: &'a PanelButton,
}

struct Opened {
    id: String,
    name: String,
}

pub async fn form_sent(call: &FormCall) -> Result<(), Failed> {
    let names = two_after(FORM, &call.custom_id);
    let (Some(guild_id), Some((panel_id, button_id))) = (call.guild_id.as_deref(), names) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let panel = AppliedPanel::find(&call.engine.db, guild_id, panel_id).await?;
    let found = panel
        .as_ref()
        .and_then(|panel| Some((panel, panel.button(button_id)?)));
    let told = match found {
        Some((panel, button)) => {
            let wanted = Wanted {
                call,
                guild_id,
                panel,
                button,
            };
            open(&wanted).await?
        }
        None => either(
            call.lang,
            "❌ Ce panneau a changé entre-temps : réessaie.",
            "❌ This panel changed in the meantime: try again.",
        ),
    };
    call.edit_answer(&Message::text(told)).await
}

/// Opens the thread; gives what the member is told.
async fn open(wanted: &Wanted<'_>) -> Result<String, Failed> {
    let Wanted {
        call,
        guild_id,
        panel,
        button,
    } = *wanted;
    let lang = call.lang;
    // Two forms sent at once would both pass the limit, and get the same number.
    let mut turn_of = format!("open:{}:{}", panel.id, button.id);
    if !button.is_numbered() {
        turn_of = format!("{turn_of}:{}", call.user_id);
    }
    let turn = wait_for_turn(guild_id, &turn_of).await;
    let opener = opener(call, guild_id);
    let refused = refusal(&call.engine.db, panel, button, &opener).await?;
    if refused.is_some() {
        return Ok(either(
            lang,
            "❌ Tu ne peux plus ouvrir de fil avec ce bouton pour le moment.",
            "❌ You can’t open a thread with this button right now.",
        ));
    }

    let parent_id = panel.parent_of(button);
    let server = server_with(guild_id, parent_id).await;
    let server = server.map_err(Refusal::from)?;
    let parent = (*server)
        .as_ref()
        .and_then(|server| server.channel(parent_id));
    let opened = match parent {
        Some(parent) => thread::create(wanted, parent).await?,
        None => Err(NotOpened::ParentMissing),
    };
    drop(turn);
    let thread = match opened {
        Ok(thread) => thread,
        Err(why) => return Ok(not_opened(wanted, &why)),
    };

    let takes_messages = parent.is_some_and(Channel::takes_messages);
    if button.target == Target::Private && button.join_requests && takes_messages {
        announce(wanted, parent_id, &thread).await;
    }
    let id = &thread.id;
    let lines = vec![
        (either(lang, "Fil", "Thread"), format!("<#{id}>"), true),
        (
            either(lang, "Propriétaire", "Owner"),
            format!("<@{}>", call.user_id),
            true,
        ),
        (either(lang, "Bouton", "Button"), button.label.clone(), true),
    ];
    let title = either(lang, "Fil ouvert", "Thread opened");
    journal::note(guild_id, panel, title, lines).await;
    Ok(either(
        lang,
        format!("✅ Ton fil est prêt : <#{id}>"),
        format!("✅ Your thread is ready: <#{id}>"),
    ))
}

fn not_opened(wanted: &Wanted<'_>, why: &NotOpened) -> String {
    let lang = wanted.call.lang;
    let reason = match why {
        NotOpened::ParentMissing => either(
            lang,
            "le salon prévu pour les fils n’existe plus",
            "the channel set for threads no longer exists",
        ),
        NotOpened::ParentInvalid => either(
            lang,
            "le salon prévu ne peut pas accueillir ce type de fil",
            "the channel set can’t host this kind of thread",
        ),
        NotOpened::BotPermissions => either(
            lang,
            "le bot n’a pas les permissions pour créer des fils dans ce salon",
            "the bot lacks permission to create threads in this channel",
        ),
        NotOpened::Refused => either(
            lang,
            "Discord a refusé la création",
            "Discord refused to create it",
        ),
    };
    either(
        lang,
        format!("❌ Impossible d’ouvrir le fil : {reason}. Préviens un admin."),
        format!("❌ Couldn’t open the thread: {reason}. Let an admin know."),
    )
}

/// Tells the channel of a private thread, with the button that asks to join it.
async fn announce(wanted: &Wanted<'_>, parent_id: &str, thread: &Opened) {
    let Wanted { call, panel, .. } = *wanted;
    let lang = call.lang;
    let Opened { id, name } = thread;
    let owner_id = &call.user_id;
    let embed = Embed {
        color: panel.colour,
        description: Some(either(
            lang,
            format!("🔒 **{name}**\nFil privé ouvert par <@{owner_id}>."),
            format!("🔒 **{name}**\nPrivate thread opened by <@{owner_id}>."),
        )),
        ..Embed::default()
    };
    let ask = either(lang, "Demander à rejoindre", "Ask to join");
    let ask = Button::new(Style::Secondary, format!("{JOIN}{id}"), ask).with_emoji("🙋");
    let message = Message::embed(embed).with_components(vec![Component::buttons(vec![ask])]);
    let message_id = match messages::post(parent_id, &message).await {
        Ok(message_id) => message_id,
        Err(error) => {
            tracing::warn!(%error, parent_id, thread_id = id, "fil privé non annoncé");
            return;
        }
    };
    if let Err(error) = opened::note_announced(&call.engine.db, id, &message_id).await {
        tracing::warn!(%error, thread_id = id, "annonce du fil non notée");
    }
}
