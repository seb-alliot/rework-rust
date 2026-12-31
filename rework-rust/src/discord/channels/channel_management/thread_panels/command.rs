//! `/thread` (`/fil`): renames the thread it is typed in, whether the bot opened it by
//! itself or for a panel, and does what the menu « Gérer » does.
use runique::prelude::tracing;

use super::{
    Here,
    actions::{self, Action, Outcome},
    manage, manages_threads, not_of_panel,
};
use base_discord::requests::messages::Message;
use base_writing::sent_values::length;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::embeds,
    sending::calls::{Call, CommandCall},
};
use guild_channels::threads::{
    auto_threads::opened::{RenameRefusal, may_rename},
    thread_panels::on_discord::{self, Change},
};

const LONGEST_NAME: usize = 100;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let title = said(call.lang, "thread_rename_title");
    let is_in_thread = call.place().is_some_and(|place| place.is_thread);
    if call.guild_id.is_none() || !is_in_thread {
        return refuse(call, &title, "thread_rename_not_thread").await;
    }
    let path = call.path();
    let Some(&subcommand) = path.first() else {
        return Ok(());
    };
    let here = Here::read(call).await?;
    if subcommand == Action::Rename.name() {
        return rename(call, here, &title).await;
    }
    let Some(here) = here else {
        let told = Outcome::refused(not_of_panel(call.lang));
        return call
            .answer_privately(&embed(call, &title, told).await)
            .await;
    };
    if subcommand == "manage" {
        return manage::show_here(&here).await;
    }
    let Some(action) = Action::named(subcommand) else {
        return Ok(());
    };
    // Each subcommand has one option at the most.
    let member = call.member("member");
    let given = [
        member.map(|member| member.user.id.to_string()),
        call.text("message").map(str::to_string),
        call.integer("seconds").map(|seconds| seconds.to_string()),
    ];
    let values: Vec<String> = given.into_iter().flatten().collect();
    call.answer_later_privately().await?;
    let outcome = actions::run(&here, action, &values).await?;
    let title = format!("/thread {subcommand}");
    call.edit_answer(&embed(call, &title, outcome).await).await
}

async fn embed(call: &Call, title: &str, outcome: Outcome) -> Message {
    Message::embed(if outcome.is_done {
        embeds::success(call.lang, title, outcome.told).await
    } else {
        embeds::failure(call.lang, title, outcome.told).await
    })
}

/// Answers with the text `name` of the locales.
async fn refuse(call: &Call, title: &str, name: &str) -> Result<(), Failed> {
    let told = Outcome::refused(said(call.lang, name));
    call.answer_privately(&embed(call, title, told).await).await
}

async fn rename(call: &CommandCall, here: Option<Here<'_>>, title: &str) -> Result<(), Failed> {
    let name = call.text("name").unwrap_or_default().trim();
    if name.is_empty() || length(name) > LONGEST_NAME {
        return refuse(call, title, "thread_rename_invalid").await;
    }
    let Some(place) = call.place() else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let outcome = match here {
        Some(here) => actions::run(&here, Action::Rename, &[name.to_string()]).await?,
        None => rename_automatic(call, place.channel_id, name).await?,
    };
    call.edit_answer(&embed(call, title, outcome).await).await
}

/// A thread the bot opened by itself, if its configuration lets the member rename it.
async fn rename_automatic(call: &Call, thread_id: &str, name: &str) -> Result<Outcome, Failed> {
    let lang = call.lang;
    let refused = |name: &str| Ok(Outcome::refused(said(lang, name)));
    let is_moderator = manages_threads(call);
    match may_rename(&call.engine.db, thread_id, &call.user_id, is_moderator).await? {
        Ok(()) => {}
        Err(RenameRefusal::NotAutoThread) => return refused("thread_rename_not_auto"),
        Err(RenameRefusal::NotAllowed) => return refused("thread_rename_not_allowed"),
    }
    let tag = call.user_tag();
    let reason = said_with(lang, "x1_thread_rename_reason", &[("user", &tag)]);
    let renamed = Change {
        name: Some(name),
        ..Change::default()
    };
    if let Err(error) = on_discord::change(thread_id, &renamed, &reason).await {
        tracing::warn!(%error, thread_id, "fil non renommé");
        return refused("thread_rename_failed");
    }
    let told = said_with(lang, "thread_rename_done", &[("name", name)]);
    Ok(Outcome::done(told))
}
