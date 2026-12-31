//! What the staff does by hand to a member, as the audit log of Discord tells it
//! (`advancedLogs.ts`): kicked, banned, allowed back, silenced, muted or deafened in voice.
//! What this bot does is told by the module that did it.
mod journals;

use runique::prelude::*;
use twilight_model::{
    gateway::event::Event,
    guild::audit_log::{AuditLogEntry, AuditLogEventType},
};

use self::journals::{Act, Told};
use crate::{
    journal::Who,
    members::profiles::{self, ActiveModel, Added},
    messages::lang_of,
};
use base_discord::server_content::server;
use discord_shared::{checks::failures::Failed, language::said_with, module::Heard};

pub async fn on_entry(heard: &Heard) -> Result<(), Failed> {
    let Event::GuildAuditLogEntryCreate(entry) = &heard.event else {
        return Ok(());
    };
    let is_told = matches!(
        entry.action_type,
        AuditLogEventType::MemberKick
            | AuditLogEventType::MemberBanAdd
            | AuditLogEventType::MemberBanRemove
            | AuditLogEventType::MemberUpdate
    );
    let (true, Some(guild), Some(by), Some(target)) =
        (is_told, entry.guild_id, entry.user_id, entry.target_id)
    else {
        return Ok(());
    };
    // Discord is asked for names: not in the place of the next events.
    let (db, entry) = (heard.engine.db.clone(), entry.0.clone());
    tokio::spawn(async move {
        follow(&db, guild.get(), (target.get(), by.get()), &entry).await;
    });
    Ok(())
}

async fn follow(db: &ADb, guild: u64, (target, by): (u64, u64), entry: &AuditLogEntry) {
    let by_id = by.to_string();
    match server::bot_id().await {
        Ok(bot_id) if bot_id == by_id => return,
        Ok(_) => {}
        Err(error) => tracing::warn!(%error, guild, "bot inconnu de lui-même"),
    }
    let guild_id = guild.to_string();
    let (target_tag, by_tag) = tokio::join!(tag_of(&guild_id, target), tag_of(&guild_id, by));
    for (user, tag) in [(target, &target_tag), (by, &by_tag)] {
        if let Some(tag) = tag
            && let Err(error) = keep_name(db, &guild_id, user, tag).await
        {
            tracing::warn!(%error, guild, user, "nom d'un membre sanctionné non enregistré");
        }
    }

    let acts = Act::all_of(entry);
    if acts.is_empty() {
        return;
    }
    let lang = lang_of(db, guild).await;
    let who = |id: u64, tag: Option<String>| Who {
        id: id.to_string(),
        tag: tag.unwrap_or_else(|| {
            said_with(
                lang,
                "y5_advancedLogs_user_fallback",
                &[("id", &id.to_string())],
            )
        }),
        reason: None,
    };
    let told = Told {
        guild,
        lang,
        target: (target, who(target, target_tag)),
        by: (by, who(by, by_tag)),
        reason: entry.reason.as_deref().unwrap_or_default().trim(),
    };
    for act in acts {
        told.send(db, act).await;
    }
}

/// The name of an account; who was just kicked or banned isn't on the server any more.
/// `None` when Discord doesn't give it.
async fn tag_of(guild_id: &str, user: u64) -> Option<String> {
    let user_id = user.to_string();
    if let Ok(member) = server::member(guild_id, &user_id).await
        && let Some(member) = (*member).as_ref()
    {
        return Some(member.user.tag());
    }
    match server::ask_user(&user_id).await {
        Ok(user) => user.map(|user| user.tag()),
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "compte illisible pour un journal");
            None
        }
    }
}

/// The case of the member shows a name even when they never talked
/// (`touchSanctionTargetIdentity`).
async fn keep_name(db: &ADb, guild_id: &str, user: u64, tag: &str) -> Result<(), DbErr> {
    let row = ActiveModel {
        user_id: Set(user.to_string()),
        user_tag: Set(Some(tag.to_string())),
        ..<ActiveModel as Default>::default()
    };
    profiles::save(db, guild_id, row, Added::default()).await
}
