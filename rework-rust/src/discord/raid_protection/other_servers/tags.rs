//! The quarantine of those who show the tag of a refused server, until they take it off. A
//! quarantine that comes from elsewhere is left alone.
// Bot: otherServersFilter.ts, `syncServerTagQuarantine`.
use runique::prelude::{AEngine, tracing};

use super::{is_free, judgement::is_refused};
use crate::{failed, refused};
use base_discord::{
    requests::messages::{Message, tell},
    server_content::server::{self, Member},
};
use discord_shared::failures::Failed;
use entities_protection::{member_jail, raid_protection_config::Model as Settings};
use guild_core::{language, network::data_server_of};
use guild_moderation::{
    applied_sanctions::{
        Person,
        by_filter::{Chosen, give},
        jail::{self, Release, Source},
    },
    bot_texts::said,
};

/// What the sanction keeps of its end.
const TAKEN_OFF: &str = "Tag de l'autre serveur retiré : quarantaine levée.";

/// Puts the member in quarantine for the tag they show, or frees them once it is gone. For
/// those who arrive too.
pub async fn follow(
    engine: &AEngine,
    guild_id: &str,
    member: &Member,
    settings: &Settings,
) -> Result<(), Failed> {
    let kept = server::server(guild_id).await.map_err(refused)?;
    let Some(server) = (*kept).as_ref() else {
        return Ok(());
    };
    if member.user.bot || is_free(server, member) {
        return Ok(());
    }
    let shown = member.user.server_tag();
    let mode = &settings.other_tags_mode;
    let shown = shown.filter(|(id, _, _)| is_refused(settings, mode, guild_id, Some(id)));

    let (db, user_id) = (&engine.db, member.id());
    let data_id = data_server_of(db, guild_id, member_jail::Entity).await;
    let held = jail::of_member(db, &data_id, user_id).await?;
    match (shown, held) {
        (Some((_, tag, _)), None) => hold(engine, guild_id, &server.name, member, tag).await,
        (None, Some(held)) if held.source == Source::ServerTag.name() => {
            let release = Release {
                note: TAKEN_OFF,
                reason_on_discord: None,
            };
            let released = jail::release(db, guild_id, &data_id, user_id, release).await;
            released.map(|_| ()).map_err(failed)
        }
        _ => Ok(()),
    }
}

async fn hold(
    engine: &AEngine,
    guild_id: &str,
    server_name: &str,
    member: &Member,
    tag: &str,
) -> Result<(), Failed> {
    let db = &engine.db;
    if !jail::is_set_up(db, guild_id).await.map_err(failed)? {
        tracing::debug!(guild_id, "tag refusé, mais aucun rôle de quarantaine");
        return Ok(());
    }
    let lang = language::spoken_on(db, guild_id).await;
    let shown = format!(" ({tag})");
    let reason = said(lang, "x7_otherservers_tag_reason", &[("tag", &shown)]);
    let chosen = Chosen {
        action: "JAIL",
        duration_min: None,
        source: Source::ServerTag,
    };
    let whom = (&Person::from(member), Some(member));
    match give(db, guild_id, whom, chosen, &reason).await {
        Ok(Some(_)) => {}
        // Above the bot.
        Ok(None) => return Ok(()),
        // What else the profile shows is still looked at.
        Err(failure) => {
            let user_id = member.id();
            tracing::warn!(?failure, guild_id, user_id, "quarantaine de tag impossible");
            return Ok(());
        }
    }
    let notice = said(lang, "x7_otherservers_tag_dm", &[("guild", server_name)]);
    let sent_from = said(lang, "y3_patch_sent_from", &[("server", server_name)]);
    let user_id = member.id();
    if let Err(error) = tell(user_id, Message::text(notice), &sent_from).await {
        tracing::debug!(%error, user_id, "membre en quarantaine non prévenu");
    }
    Ok(())
}
