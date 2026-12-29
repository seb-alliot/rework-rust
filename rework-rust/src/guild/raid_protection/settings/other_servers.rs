//! `POST /raid-protection/other-servers`: a server more in the list of those members may,
//! or may not, bring here, found from an invitation to it.
// Bot: raidProtection.ts, otherServersFilter.ts.
use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{of_server, settings_changes::check_write, shown_settings};
use crate::answer_of;
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::server_content::invitations;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_protection::raid_protection_config::{ActiveModel, Model};
use guild_core::access::{InGuild, Own};

const MOST_SERVERS: usize = 25;

pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let saved = add(&engine, &member, text(sent.get("invite"))).await?;
    Ok(answer_of("config", shown_settings(&saved)))
}

/// `invitation` is a code or a whole address.
pub async fn add(engine: &AEngine, member: &InGuild, invitation: &str) -> Result<Model, Failure> {
    let db = &engine.db;
    check_write(db, member).await?;
    let invalid = || {
        let why = t("api.raid_server_invite_invalid");
        Failure::refused(StatusCode::BAD_REQUEST, &why)
    };
    let code = invitation.trim().rsplit('/').next().unwrap_or_default();
    let code = code.split(['?', '#']).next().unwrap_or_default();
    let is_code = |letter: char| letter.is_ascii_alphanumeric() || letter == '-';
    if code.is_empty() || !code.chars().all(is_code) {
        return Err(invalid());
    }
    // An invitation between friends or to a group leads to no server.
    let found = invitations::read_one(code).await?;
    let found = found.and_then(|found| found.guild).ok_or_else(invalid)?;

    let saved = of_server(db, &member.guild_id).await?;
    let mut servers = saved.other_servers.clone().unwrap_or_default();
    let of_it = format!("{}|", found.id);
    servers.retain(|listed| !listed.starts_with(&of_it));
    if servers.len() >= MOST_SERVERS {
        let why = tf("api.raid_servers_too_many", &[MOST_SERVERS]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    let name = found.name.unwrap_or_default().replace('|', " ");
    servers.push(format!("{of_it}{name}"));
    let mut changes: ActiveModel = saved.into();
    changes.other_servers = Set(Some(servers));
    let saved = changes.update(db).await?;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(saved)
}
