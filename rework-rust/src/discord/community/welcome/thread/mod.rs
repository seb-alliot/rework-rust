//! The thread opened for a newcomer (`welcomeThreadService.ts`).
pub mod cleanup;
pub mod presentation;
mod sequence;
mod webhook;

use runique::prelude::*;

use self::sequence::Walk;
use super::{newcomer::Newcomer, texts};
use base_database::db::now;
use base_discord::server_content::{
    server::kind,
    threads::{self, NewThread},
};
use base_writing::sent_values::cut_text;
use discord_shared::{checks::failures::Failed, language::said_with};
use entities_servers::welcome_thread_created as created;
use guild_core::language::spoken_on;
use guild_welcome::thread as settings;

const LONGEST_NAME: usize = 100;

/// Opens the thread, then walks the newcomer through it aside: it takes minutes.
pub async fn open(newcomer: &Newcomer) -> Result<(), Failed> {
    let (db, guild_id) = (&newcomer.engine.db, newcomer.guild_id.as_str());
    let saved = settings::settings_of(db, guild_id).await?;
    if !saved.enabled {
        return Ok(());
    }
    let chosen = saved.channel_id.as_deref();
    let Some(channel) = chosen.and_then(|id| newcomer.server().channel(id)) else {
        return Ok(());
    };
    if !matches!(channel.kind, kind::TEXT | kind::ANNOUNCEMENT) {
        return Ok(());
    }
    let (steps, pages) = tokio::try_join!(
        settings::steps_of(db, guild_id),
        settings::pages_of(db, guild_id)
    )?;

    let lang = spoken_on(db, guild_id).await;
    let member = &newcomer.member;
    let template = saved.thread_name_template.as_str();
    let counts = texts::counts_for(guild_id, &[template]).await;
    let name = texts::filled(template, newcomer.server(), member, counts);
    let name = match name.trim() {
        "" => {
            let user = member.user.username.as_str();
            said_with(lang, "x6_wthread_default_name", &[("user", user)])
        }
        name => name.to_string(),
    };
    let thread = NewThread {
        name: cut_text(&name, LONGEST_NAME),
        is_private: channel.kind == kind::TEXT && saved.thread_mode == "private",
        is_open_to_invites: false,
        minutes_before_archive: Some(match saved.auto_archive_minutes {
            60 => 60,
            4320 => 4320,
            10_080 => 10_080,
            _ => 1440,
        }),
    };
    let tag = member.user.tag();
    let reason = said_with(lang, "x6_wthread_reason_thread", &[("tag", &tag)]);
    let thread_id = threads::open_or_why(&channel.id, channel.kind, &thread, &reason).await?;

    // Only the threads written here are removed once quiet: the bot opens others there.
    let written = created::Entity::insert(created::ActiveModel {
        thread_id: Set(thread_id.clone()),
        guild_id: Set(guild_id.to_string()),
        created_at: Set(now()),
    })
    .exec_without_returning(db)
    .await;
    if let Err(error) = written {
        tracing::warn!(%error, guild_id, thread_id, "fil d'accueil non enregistré, il ne sera pas purgé");
    }
    if let Err(error) = threads::add_member(&thread_id, member.id()).await {
        tracing::warn!(%error, guild_id, thread_id, "membre non ajouté à son fil d'accueil");
    }

    let walk = Walk {
        newcomer: newcomer.clone(),
        channel_id: channel.id.clone(),
        thread_id,
        lang,
        settings: saved,
        steps,
        pages,
    };
    tokio::spawn(async move {
        if let Err(failure) = walk.run().await {
            let (guild_id, thread_id) = (&walk.newcomer.guild_id, &walk.thread_id);
            tracing::error!(%failure, guild_id, thread_id, "séquence d'accueil interrompue");
        }
    });
    Ok(())
}
