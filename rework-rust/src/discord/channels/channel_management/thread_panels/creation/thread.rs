//! The thread itself: created, noted, then started with the answers of the form.
use runique::prelude::{Utc, tracing};

use super::{NotOpened, Opened, Wanted};
use crate::{
    auto_threads::server_with,
    thread_panels::{
        CLOSE, MANAGE, MOST_TAGS, RESOLVE, either,
        opening::{TAGS, TITLE, field_of},
    },
};
use base_discord::{
    Refusal,
    requests::{
        by_secret::written_as_json,
        messages::{
            self, Mentions, Message,
            components::{Button, Component, Style},
        },
    },
    rights::permissions::{
        CREATE_PRIVATE_THREADS, CREATE_PUBLIC_THREADS, SEND_MESSAGES, SEND_MESSAGES_IN_THREADS,
    },
    server_content::{
        channel_changes,
        server::{self, Channel, bot_id, kind},
        threads,
    },
};
use discord_shared::{checks::failures::Failed, language::said_with};
use guild_channels::threads::thread_panels::{
    applied::{PanelButton, Target},
    naming::{Answer, Named},
    on_discord::{self, Opening},
    opened::{self, NewThread},
};

/// The thread, with its row and its first message: all of them or none.
pub async fn create(
    wanted: &Wanted<'_>,
    parent: &Channel,
) -> Result<Result<Opened, NotOpened>, Failed> {
    let Wanted {
        call,
        guild_id,
        panel,
        button,
    } = *wanted;
    let hosts = match button.target {
        Target::Forum => matches!(parent.kind, kind::FORUM | kind::MEDIA),
        Target::Private => parent.kind == kind::TEXT,
        Target::Public => matches!(parent.kind, kind::TEXT | kind::ANNOUNCEMENT),
    };
    if !hosts {
        return Ok(Err(NotOpened::ParentInvalid));
    }
    if !bot_may_open(guild_id, &parent.id, button.target).await? {
        return Ok(Err(NotOpened::BotPermissions));
    }

    let db = &call.engine.db;
    let number = opened::count(db, &panel.id, &button.id).await? + 1;
    let title = call.text(TITLE).unwrap_or_default().trim();
    let name = button.thread_name(&Named {
        title,
        shown_name: call.shown_name(),
        username: &call.user.name,
        number,
        now: Utc::now(),
        lang: call.lang,
    });
    let first = first_message(wanted, title, number);
    let is_forum = button.target == Target::Forum;
    let message = if is_forum {
        Some(written_as_json(&first).await.map_err(Refusal::from)?)
    } else {
        None
    };
    let reason = said_with(
        call.lang,
        "y6_tpanel_reason_open",
        &[("name", &panel.name), ("tag", &call.user_tag())],
    );
    let chosen = call.chosen(TAGS).unwrap_or_default();
    let opening = Opening {
        button,
        name: &name,
        tags: &tags_of(button, &chosen),
        message,
    };
    let panel_id = &panel.id;
    let thread_id = match on_discord::open(parent, opening, &reason).await {
        Ok(thread_id) => thread_id,
        Err(error) => {
            tracing::error!(%error, guild_id, panel_id, "création du fil impossible");
            return Ok(Err(NotOpened::Refused));
        }
    };
    // Without its row, nobody could manage the thread.
    let row = NewThread {
        thread_id: &thread_id,
        guild_id,
        panel_id,
        button_id: &button.id,
        parent_id: &parent.id,
        owner_id: &call.user_id,
    };
    if let Err(error) = opened::remember(db, &row).await {
        take_back(&thread_id).await;
        return Err(error.into());
    }
    if !is_forum && !start(&thread_id, &call.user_id, &first).await {
        take_back(&thread_id).await;
        opened::forget(db, &thread_id).await?;
        return Ok(Err(NotOpened::Refused));
    }
    Ok(Ok(Opened {
        id: thread_id,
        name,
    }))
}

async fn bot_may_open(guild_id: &str, parent_id: &str, target: Target) -> Result<bool, Failed> {
    let needed = match target {
        Target::Forum => SEND_MESSAGES,
        Target::Private => CREATE_PRIVATE_THREADS | SEND_MESSAGES_IN_THREADS,
        Target::Public => CREATE_PUBLIC_THREADS | SEND_MESSAGES_IN_THREADS,
    };
    let bot_id = bot_id().await.map_err(Refusal::from)?;
    let server = server_with(guild_id, parent_id).await;
    let server = server.map_err(Refusal::from)?;
    let bot = server::member(guild_id, &bot_id).await;
    let bot = bot.map_err(Refusal::from)?;
    Ok(match (&*server, &*bot) {
        (Some(server), Some(bot)) => server.allows(parent_id, bot, needed),
        _ => false,
    })
}

/// Those put on each post first, then those the member picked.
fn tags_of<'a>(button: &'a PanelButton, chosen: &'a [String]) -> Vec<&'a str> {
    let choices = &button.forum_choice_tag_ids;
    let chosen = chosen.iter().filter(|id| choices.contains(id));
    let mut tags: Vec<&str> = Vec::new();
    for id in button.forum_tag_ids.iter().chain(chosen) {
        if !tags.contains(&id.as_str()) {
            tags.push(id);
        }
    }
    tags.truncate(MOST_TAGS);
    tags
}

fn first_message(wanted: &Wanted<'_>, title: &str, number: u64) -> Message {
    let Wanted { call, button, .. } = *wanted;
    let lang = call.lang;
    let answers: Vec<Answer<'_>> = button
        .questions
        .iter()
        .map(|question| Answer {
            label: &question.label,
            value: call.text(&field_of(&question.id)).unwrap_or_default(),
        })
        .collect();
    let mut buttons = vec![
        Button::new(Style::Secondary, MANAGE, either(lang, "Gérer", "Manage")).with_emoji("⚙️"),
        Button::new(Style::Secondary, CLOSE, either(lang, "Fermer", "Close")).with_emoji("🔒"),
    ];
    if button.target == Target::Forum && button.resolved_tag_id.is_some() {
        let resolved = either(lang, "Résolu", "Resolved");
        buttons.push(Button::new(Style::Success, RESOLVE, resolved).with_emoji("✅"));
    }
    Message::text(button.first_message(&call.user_id, title, &answers, number))
        .with_components(vec![Component::buttons(buttons)])
        .notifying(Mentions::Only {
            users: vec![call.user_id.clone()],
            roles: button.mention_role_ids.clone(),
        })
}

/// Lets the owner in and posts the first message; `false` when Discord refused it.
async fn start(thread_id: &str, owner_id: &str, first: &Message) -> bool {
    // The message names them, which lets them in too.
    if let Err(error) = threads::add_member(thread_id, owner_id).await {
        tracing::warn!(%error, thread_id, "propriétaire non ajouté au fil");
    }
    let message_id = match messages::post(thread_id, first).await {
        Ok(message_id) => message_id,
        Err(error) => {
            tracing::error!(%error, thread_id, "message de départ du fil refusé");
            return false;
        }
    };
    if let Err(error) = messages::pin(thread_id, &message_id, "").await {
        tracing::warn!(%error, thread_id, "message de départ non épinglé");
    }
    true
}

async fn take_back(thread_id: &str) {
    if let Err(error) = channel_changes::remove(thread_id, "").await {
        tracing::error!(%error, thread_id, "fil inachevé non retiré");
    }
}
