//! Who gets their first role of the staff is invited to its server
//! (`staffServerService.ts`, `sendOnboardingInvite`).
use runique::prelude::*;
use twilight_model::user::User;

use base_discord::{requests::messages::Message, server_content::server};
use base_memory::short_memory::ShortMemory;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    module::Heard,
    sending::calls::tag_of,
};
use entities_team::staff_server_link as link;
use guild_core::language;
use guild_moderation::bot_invitations::{open_for_one, source_of};
use member_notifications::{
    kinds::{STAFF_SERVER_INVITE, Severity},
    sending::{Notice, send_and_see},
};

use crate::following::{name_of, write_in};

/// Discord may tell of several changes in a row: one invitation is enough.
const NOT_AGAIN_FOR: Duration = Duration::from_secs(3600);

static INVITED: LazyLock<ShortMemory<()>> = LazyLock::new(|| ShortMemory::new(NOT_AGAIN_FOR));

pub async fn invite(heard: &Heard, link: &link::Model, user: &User) {
    if !link.onboarding_invite_enabled {
        return;
    }
    if let Err(failure) = send(heard, link, user).await {
        let (link_id, user_id) = (&link.id, user.id.get());
        tracing::warn!(%failure, link_id, user_id, "membre du staff non invité");
    }
}

async fn send(heard: &Heard, link: &link::Model, user: &User) -> Result<(), Failed> {
    let db = &heard.engine.db;
    let user_id = user.id.to_string();
    let (main_id, staff_id) = (link.main_guild_id.as_str(), link.staff_guild_id.as_str());
    let is_known = server::server(staff_id).await?.is_some();
    if !is_known || server::ask_member(staff_id, &user_id).await?.is_some() {
        return Ok(());
    }
    let name = format!("{}:{user_id}", link.id);
    if INVITED.recall(&name).is_some() {
        return Ok(());
    }
    INVITED.keep(&name, ());

    let lang = language::spoken_on(db, main_id).await;
    let guild = name_of(main_id).await;
    let chosen = link.onboarding_invite_channel_id.as_deref();
    let reason = said(lang, "x9_ss_invite_reason");
    let source = source_of("Staff", &guild);
    let invitation = open_for_one(db, staff_id, chosen, &reason, source).await;
    let Some(address) = invitation else {
        tracing::warn!(guild_id = staff_id, "aucun salon où inviter le staff");
        return Ok(());
    };

    let title = said_with(lang, "x9_ss_welcome_title", &[("guild", &guild)]);
    let message = said_with(lang, "x9_ss_welcome_message", &[("url", &address)]);
    let notice = Notice {
        guild_id: main_id,
        user_id: &user_id,
        kind: &STAFF_SERVER_INVITE,
        title: &title,
        message: &message,
        severity: Severity::Success,
        link: Some(&address),
        actor_id: None,
        data: None,
    };
    let is_told = send_and_see(db, notice).await.unwrap_or_else(|error| {
        tracing::warn!(%error, "invitation au serveur staff non notifiée");
        false
    });

    let tag = tag_of(user);
    let mut values = vec![("tag", tag.as_str()), ("id", &user_id)];
    let told = if is_told {
        "x9_ss_invite_sent"
    } else {
        values.push(("url", &address));
        "x9_ss_invite_failed"
    };
    match &link.main_log_channel_id {
        Some(channel_id) => {
            let told = Message::text(said_with(lang, told, &values));
            write_in(main_id, channel_id, &told).await;
        }
        None if !is_told => {
            tracing::warn!(
                user_id,
                guild_id = main_id,
                "invitation au staff non délivrée"
            );
        }
        None => {}
    }
    Ok(())
}
