//! `/suggestion-config`: turning the module on or off, and posting the button that opens
//! the form.
use runique::prelude::tracing;

use super::OPEN_FORM;
use base_discord::{
    requests::messages::{
        self, Embed, Message,
        components::{Button, Component, Style},
    },
    server_content::channels,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::{Call, CommandCall},
};
use guild_suggestions::{WAITING_COLOR, module_switch};

/// What is answered: `title` is the end of the key of its text.
enum Told {
    Done { title: &'static str, text: String },
    Refused { title: &'static str, text: String },
}

pub async fn configure(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        let refusal = said(call.lang, "b5_guild_only");
        return call.answer_privately(&Message::text(refusal)).await;
    };
    call.answer_later_privately().await?;
    let channel_id = call
        .channel("channel")
        .map(|channel| channel.id.to_string());
    let told = match (call.path().as_slice(), channel_id) {
        (["enable"], Some(channel_id)) => turn_on(call, guild_id, channel_id).await,
        (["disable"], _) => turn_off(call, guild_id).await,
        (["status"], _) => status(call, guild_id).await,
        (["send-embed"], Some(channel_id)) => send_button(call, guild_id, &channel_id).await,
        _ => return Ok(()),
    };
    let embed = match told {
        Told::Done { title, text } => embeds::success(call.lang, &word(call, title), text).await,
        Told::Refused { title, text } => embeds::failure(call.lang, &word(call, title), text).await,
    };
    call.edit_answer(&Message::embed(embed)).await
}

fn word(call: &Call, key: &str) -> String {
    said(call.lang, &format!("b5_suggestcfg_{key}"))
}

fn word_with_channel(call: &Call, key: &str, channel: &str) -> String {
    let key = format!("b5_suggestcfg_{key}");
    said_with(call.lang, &key, &[("channel", channel)])
}

fn failed(call: &Call, key: &str) -> Told {
    Told::Refused {
        title: "error_title",
        text: word(call, key),
    }
}

async fn turn_on(call: &Call, guild_id: &str, channel_id: String) -> Told {
    let channel = format!("<#{channel_id}>");
    if let Err(failure) = module_switch::turn_on(&call.engine, guild_id, channel_id).await {
        tracing::warn!(?failure, guild_id, "module des suggestions non activé");
        return failed(call, "enable_error");
    }
    Told::Done {
        title: "enabled_title",
        text: word_with_channel(call, "enabled_desc", &channel),
    }
}

async fn turn_off(call: &Call, guild_id: &str) -> Told {
    if let Err(failure) = module_switch::turn_off(&call.engine, guild_id).await {
        tracing::warn!(?failure, guild_id, "module des suggestions non désactivé");
        return failed(call, "disable_error");
    }
    Told::Done {
        title: "disabled_title",
        text: word(call, "disabled_desc"),
    }
}

async fn status(call: &Call, guild_id: &str) -> Told {
    let chosen = match module_switch::read(&call.engine.db, guild_id).await {
        Ok(Some(chosen)) => chosen,
        Ok(None) => return failed(call, "status_missing"),
        Err(error) => {
            tracing::warn!(%error, guild_id, "état des suggestions illisible");
            return failed(call, "status_error");
        }
    };
    let text = if chosen.is_on {
        let channel = chosen
            .channel_id
            .map_or_else(|| word(call, "status_no_channel"), |id| format!("<#{id}>"));
        word_with_channel(call, "status_on", &channel)
    } else {
        word(call, "status_off")
    };
    Told::Done {
        title: "status_title",
        text,
    }
}

async fn send_button(call: &Call, guild_id: &str, channel_id: &str) -> Told {
    match module_switch::read(&call.engine.db, guild_id).await {
        Ok(Some(chosen)) if chosen.is_on => {}
        Ok(_) => {
            return Told::Refused {
                title: "embed_off_title",
                text: word(call, "embed_off_desc"),
            };
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, "état des suggestions illisible");
            return failed(call, "embed_error");
        }
    }
    let posted = match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => messages::post(channel_id, &invitation(call)).await,
        Ok(None) => return failed(call, "embed_invalid_channel"),
        Err(error) => Err(error),
    };
    if let Err(error) = posted {
        tracing::warn!(%error, guild_id, channel_id, "bouton des suggestions non envoyé");
        return failed(call, "embed_error");
    }
    Told::Done {
        title: "embed_sent_title",
        text: word_with_channel(call, "embed_sent_desc", &format!("<#{channel_id}>")),
    }
}

/// What invites the members of a channel to suggest something.
fn invitation(call: &Call) -> Message {
    let word = |key: &str| word(call, &format!("embed_{key}"));
    let button = Button::new(Style::Primary, OPEN_FORM, word("button"));
    Message::embed(Embed {
        title: word("title"),
        description: Some(word("desc")),
        color: WAITING_COLOR,
        fields: vec![
            (word("how_name"), word("how_value"), false),
            (word("rules_name"), word("rules_value"), false),
        ],
        ..Embed::default()
    })
    .with_components(vec![Component::buttons(vec![button])])
}
