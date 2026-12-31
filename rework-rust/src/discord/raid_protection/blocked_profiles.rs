//! The profiles the AutoMod of Discord blocked: their members are in quarantine here too,
//! until they change what it refused. A quarantine begun for anything else is left alone.
// Bot: jailService.ts, `syncDiscordQuarantine`.
use runique::prelude::*;

use crate::{failed, refused};
use base_discord::{
    requests::messages::{Message, tell},
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Member},
};
use discord_shared::failures::Failed;
use entities_protection::{member_jail, raid_protection_config::Model};
use guild_core::{language, network::data_server_of};
use guild_moderation::{
    applied_sanctions::{
        Person,
        by_filter::{Chosen, give},
        jail::{self, Release, Source},
    },
    bot_texts::said,
};

/// What Discord blocked, by its mark on the member.
const BLOCKED: [(u64, &str); 3] = [
    (1 << 7, "x7_jail_quarantine_nick"),
    (1 << 8, "x7_jail_quarantine_bio"),
    (1 << 10, "x7_jail_quarantine_tag"),
];

/// What the sanction keeps of its end.
const PUT_RIGHT: &str = "Profil corrigé (quarantaine AutoMod Discord levée).";

/// Holds the member whose profile is blocked, or frees them once they changed it.
pub async fn follow(db: &ADb, settings: &Model, member: &Member) -> Result<(), Failed> {
    let (guild_id, user_id) = (settings.guild_id.as_str(), member.id());
    let server = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*server).as_ref() else {
        return Ok(());
    };
    if member.user.bot || server.grants(member, ADMINISTRATOR) {
        return Ok(());
    }
    let is_followed = settings.discord_quarantine_sync_enabled;
    let data_id = data_server_of(db, guild_id, member_jail::Entity).await;
    let held = jail::of_member(db, &data_id, user_id).await?;
    let is_held_for_it = match &held {
        Some(held) if held.source == Source::DiscordQuarantine.name() => true,
        None if is_followed => false,
        _ => return Ok(()),
    };

    // The event leaves these marks out.
    let blocked: Vec<&str> = if is_followed {
        let member = server::ask_member(guild_id, user_id).await;
        let Some(member) = member.map_err(refused)? else {
            return Ok(());
        };
        let marks = BLOCKED.iter().filter(|(mark, _)| member.flags & mark != 0);
        marks.map(|(_, key)| *key).collect()
    } else {
        Vec::new()
    };
    match (blocked.is_empty(), is_held_for_it) {
        (false, false) => hold(db, guild_id, &server.name, member, &blocked).await,
        (true, true) => {
            let how = Release {
                note: PUT_RIGHT,
                reason_on_discord: None,
            };
            let freed = jail::release(db, guild_id, &data_id, user_id, how).await;
            freed.map(|_| ()).map_err(failed)
        }
        _ => Ok(()),
    }
}

async fn hold(
    db: &ADb,
    guild_id: &str,
    server_name: &str,
    member: &Member,
    blocked: &[&str],
) -> Result<(), Failed> {
    if !jail::is_set_up(db, guild_id).await.map_err(failed)? {
        tracing::debug!(guild_id, "profil bloqué, mais aucun rôle de quarantaine");
        return Ok(());
    }
    let lang = language::spoken_on(db, guild_id).await;
    let reasons: Vec<String> = blocked.iter().map(|key| said(lang, key, &[])).collect();
    let reasons = reasons.join(", ");
    let values = [("guild", server_name), ("reasons", reasons.as_str())];
    let reason = said(lang, "x7_jail_discord_quarantine_reason", &values);
    let chosen = Chosen {
        action: "JAIL",
        duration_min: None,
        source: Source::DiscordQuarantine,
    };
    let whom = (&Person::from(member), Some(member));
    let given = give(db, guild_id, whom, chosen, &reason).await;
    // `None` for a member above the bot. Who isn't held isn't told that they are.
    if given.map_err(failed)?.is_none() {
        return Ok(());
    }
    let notice = said(lang, "x7_jail_discord_quarantine_dm", &values);
    let sent_from = said(lang, "y3_patch_sent_from", &[("server", server_name)]);
    let user_id = member.id();
    if let Err(refusal) = tell(user_id, Message::text(notice), &sent_from).await {
        tracing::debug!(%refusal, guild_id, user_id, "membre en quarantaine non prévenu");
    }
    Ok(())
}
