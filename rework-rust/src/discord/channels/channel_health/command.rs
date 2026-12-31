//! `/channelhealth`: judges the channels, archives one, or changes the settings
//! (`apps/bot/src/commands/admin/channelhealth.ts`).
use runique::prelude::*;

use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{Panel, SUCCESS, done, refusal},
    sending::calls::CommandCall,
};
use guild_channels::health::{
    channel_analysis::judge,
    channel_health::{Changes, write},
    moved_channels::put_away,
};

use crate::shown;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let path = call.path();
    if path.as_slice() == ["analyse"] {
        call.answer_later().await?;
    } else {
        call.answer_later_privately().await?;
    }
    let emojis = Emojis::of_discord().await;
    let answer = match path.as_slice() {
        ["analyse"] => {
            let judged = judge(&call.engine.db, guild_id).await?;
            shown::analysis(call.lang, &emojis, judged.as_ref())
        }
        ["activer"] => turn_on(call, &emojis, guild_id).await?,
        ["desactiver"] => {
            let off = Changes {
                enabled: Some(false),
                ..Changes::default()
            };
            write(&call.engine, guild_id, off).await?;
            done(
                &emojis,
                &word(call, "disabled_title"),
                &word(call, "disabled_body"),
            )
        }
        ["archiver"] => archive(call, &emojis, guild_id).await,
        ["config"] => configure(call, &emojis, guild_id).await?,
        _ => return Ok(()),
    };
    call.edit_answer(&answer).await
}

/// `name`: the end of the name of the text.
fn word(call: &CommandCall, name: &str) -> String {
    said(call.lang, &format!("x1_channelhealth_{name}"))
}

fn worded(call: &CommandCall, name: &str, value: (&str, &str)) -> String {
    said_with(call.lang, &format!("x1_channelhealth_{name}"), &[value])
}

async fn turn_on(call: &CommandCall, emojis: &Emojis, guild_id: &str) -> Result<Message, Failed> {
    let told_in = call.channel("salon-alertes");
    let told_in = told_in.map(|channel| channel.id.to_string());
    let on = Changes {
        enabled: Some(true),
        alert_channel_id: told_in.clone().map(Some),
        ..Changes::default()
    };
    write(&call.engine, guild_id, on).await?;
    let text = match &told_in {
        Some(id) => worded(call, "enabled_desc_channel", ("id", id)),
        None => word(call, "enabled_desc_none"),
    };
    Ok(done(emojis, &word(call, "enabled_title"), &text))
}

async fn archive(call: &CommandCall, emojis: &Emojis, guild_id: &str) -> Message {
    let chosen = call.channel("salon");
    let channel_id = chosen.map(|channel| channel.id.to_string());
    let channel_id = channel_id.unwrap_or_default();
    let archived = put_away(&call.engine, guild_id, &channel_id).await;
    let (tell, title, text): (fn(&Emojis, &str, &str) -> Message, _, _) = match archived {
        Ok(()) => (done, "archived_title", "archived_body"),
        Err(failure) => {
            tracing::warn!(?failure, guild_id, channel_id, "salon non archivé");
            (refusal, "archive_fail_title", "archive_fail_body")
        }
    };
    let text = worded(call, text, ("id", &channel_id));
    tell(emojis, &word(call, title), &text)
}

async fn configure(call: &CommandCall, emojis: &Emojis, guild_id: &str) -> Result<Message, Failed> {
    let split = call.text("mode-split");
    let archive = call.text("mode-archive");
    let days = call.integer("periode");

    let mut lines = Vec::new();
    let mut line = |name: &str, value: (&str, &str)| {
        lines.push(format!(":arrow: {}", worded(call, name, value)));
    };
    if let Some(mode) = split {
        line("change_split", ("value", mode));
    }
    if let Some(mode) = archive {
        line("change_archive", ("value", mode));
    }
    if let Some(days) = days {
        line("change_period", ("days", &days.to_string()));
    }
    if lines.is_empty() {
        let (title, text) = (word(call, "config_title"), word(call, "config_none"));
        return Ok(done(emojis, &title, &text));
    }
    let changes = Changes {
        split_mode: split.map(str::to_string),
        archive_mode: archive.map(str::to_string),
        analysis_period_days: days.and_then(|days| i32::try_from(days).ok()),
        ..Changes::default()
    };
    write(&call.engine, guild_id, changes).await?;
    let title = word(call, "config_updated");
    let panel = Panel {
        color: SUCCESS,
        title: emojis.draw(&format!(":settings: {title}")),
        picture: None,
        parts: vec![
            Component::separator(true),
            Component::text(emojis.draw(&lines.join("\n"))),
        ],
        footer: "Channel Health".to_string(),
    };
    Ok(panel.drawn(emojis))
}
