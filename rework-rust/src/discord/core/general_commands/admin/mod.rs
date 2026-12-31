//! `/admin`: what is saved of the server, the channel of the GitHub releases, and the
//! figures of the bot (`apps/bot/src/commands/admin/admin.ts`).
mod stats;

use runique::{
    prelude::*,
    sea_orm::{ActiveValue::Set, DerivePartialModel},
    translation::Lang,
};

use base_bot::told::after_write::{PAST_MESSAGES, tell_bot_about};
use base_database::{db::create_or_change, server_part::ServerPart};
use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use base_writing::sent_values::Filled;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{self, PRIMARY},
    sending::calls::{CommandCall, Suggestion},
};
use entities_servers::guild;
use guild_core::modules::usage::COUNTED;
use twilight_model::channel::ChannelType;

const MOST_SUGGESTIONS: usize = 25;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let emojis = Emojis::of_discord().await;
    let Some(guild_id) = call.guild_id.as_deref() else {
        return call
            .answer_privately(&refusal(call.lang, &emojis, &text(call.lang, "guild_only")))
            .await;
    };
    match call.path().as_slice() {
        ["info"] => show_saved(call, guild_id, &emojis).await,
        ["set-releases-channel"] => choose_releases_channel(call, guild_id, &emojis).await,
        ["rescan-stats"] => count_past_messages(call, guild_id, &emojis).await,
        _ => stats::show(call, guild_id, &emojis).await,
    }
}

/// The modules whose name holds what is typed.
pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    let typed = call.typed().map_or("", |(_, typed)| typed).to_lowercase();
    let suggestions = COUNTED
        .iter()
        .filter(|name| name.to_lowercase().contains(&typed))
        .take(MOST_SUGGESTIONS)
        .map(|name| Suggestion {
            name: (*name).to_owned(),
            value: (*name).to_owned(),
        });
    call.suggest(&Vec::from_iter(suggestions)).await
}

fn text(lang: Lang, name: &str) -> String {
    said(lang, &format!("adm_{name}"))
}

fn text_with(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    said_with(lang, &format!("adm_{name}"), values)
}

fn refusal(lang: Lang, emojis: &Emojis, why: &str) -> Message {
    panels::refusal(emojis, &text(lang, "error"), why)
}

/// A panel: its title, what it is about, then its parts under a line.
fn panel(title: String, about: String, parts: impl IntoIterator<Item = String>) -> Message {
    let mut shown = vec![
        Component::text(format!("### {title}")),
        Component::text(about),
        Component::separator(true),
    ];
    shown.extend(parts.into_iter().map(Component::text));
    Message::components(vec![Component::container(Some(PRIMARY), shown)])
}

fn state(lang: Lang, emojis: &Emojis, is_on: bool) -> String {
    let (emoji, name) = match is_on {
        true => (":success:", "enabled"),
        false => (":error:", "disabled"),
    };
    format!("{} {}", emojis.draw(emoji), text(lang, name))
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Releases {
    github_releases_channel_id: Option<String>,
    github_releases_enabled: bool,
    github_repositories: Option<Vec<String>>,
}

async fn show_saved(call: &CommandCall, guild_id: &str, emojis: &Emojis) -> Result<(), Failed> {
    let lang = call.lang;
    let saved = Releases::of_server(&call.engine.db, guild_id).await?;
    let channel = saved.as_ref();
    let channel = channel.and_then(|saved| saved.github_releases_channel_id.filled());
    let channel = channel.map_or_else(
        || {
            let error = emojis.draw(":error:");
            format!("{error} {}", text(lang, "not_configured"))
        },
        |id| format!("<#{id}>"),
    );
    let followed = saved.filter(|saved| saved.github_releases_enabled);
    let mut releases = state(lang, emojis, followed.is_some());
    if let Some(followed) = followed {
        let count = followed.github_repositories.map_or(0, |all| all.len());
        releases.push_str(&format!(" ({count} repos)"));
    }
    let title = format!("{} {}", emojis.draw(":settings:"), text(lang, "info_title"));
    let parts = [
        ("info_releases_channel", channel),
        ("info_releases", releases),
    ];
    let parts = parts.map(|(name, value)| format!("**{}**\n{value}", text(lang, name)));
    call.answer_privately(&panel(title, text(lang, "info_subtitle"), parts))
        .await
}

async fn choose_releases_channel(
    call: &CommandCall,
    guild_id: &str,
    emojis: &Emojis,
) -> Result<(), Failed> {
    let lang = call.lang;
    let channel = call.channel("channel").filter(|channel| {
        matches!(
            channel.kind,
            ChannelType::GuildText | ChannelType::GuildAnnouncement
        )
    });
    let Some(channel) = channel else {
        let refusal = refusal(lang, emojis, &text(lang, "not_text"));
        return call.answer_privately(&refusal).await;
    };
    let row = guild::ActiveModel {
        id: Set(guild_id.to_owned()),
        github_releases_channel_id: Set(Some(channel.id.to_string())),
        ..Default::default()
    };
    create_or_change(&call.engine.db, row, &[guild::Column::Id]).await?;
    let mention = format!("<#{}>", channel.id);
    let details = text_with(lang, "releases_set_desc", &[("channel", &mention)]);
    let done = panels::done(emojis, &text(lang, "releases_set_title"), &details);
    call.answer_privately(&done).await
}

/// The TypeScript bot counts them.
async fn count_past_messages(
    call: &CommandCall,
    guild_id: &str,
    emojis: &Emojis,
) -> Result<(), Failed> {
    #[derive(Serialize)]
    struct Asked {
        force: bool,
    }

    let lang = call.lang;
    let force = call.boolean("force").unwrap_or(false);
    tell_bot_about(guild_id, PAST_MESSAGES, Asked { force });
    let forced = match force {
        true => "rescan_forced_yes",
        false => "rescan_forced_no",
    };
    let values = [
        ("arrow", &*emojis.draw(":arrow:")),
        ("forced", &text(lang, forced)),
    ];
    let details = text_with(lang, "rescan_desc", &values);
    let done = panels::done(emojis, &text(lang, "rescan_title"), &details);
    call.answer_privately(&done).await
}
