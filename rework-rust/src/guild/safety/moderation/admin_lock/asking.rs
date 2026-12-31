//! Holding back an administrator role somebody gives through the bot: a request is written,
//! and those who may decide are told.
// Bot: adminLockService.ts, `guardAdminGrant`.
use runique::{prelude::*, sea_orm::DerivePartialModel, translation::Lang};

use super::{decision::is_trusted, private_copies, request_message::written};
use crate::applied_sanctions::Person;
use base_discord::{
    requests::messages::{post, tell_and_locate},
    rights::permissions::ADMINISTRATOR,
    server_content::server::{self, Role, Server},
};
use base_web::response::Failure;
use entities_kotbo_admin::admin_permission_request::{
    ActiveModel, AdminPermissionRequestType as Kind, Model,
};
use entities_protection::auto_mod_config;
use guild_core::language;
use guild_discord_logs::event_channel::channel_for;

/// The event of the journals.
const EVENT: &str = "security_admin_lock";
const BY_COMMAND: &str = "SLASH_COMMAND";

/// What the server chose for its lock.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "auto_mod_config::Entity")]
pub struct Lock {
    admin_lock_enabled: bool,
    admin_lock_security_role_ids: Option<Vec<String>>,
    admin_lock_notify_channel_id: Option<String>,
}

/// The lock, when it keeps `user_id` from giving the role by a command.
pub async fn lock_against(
    db: &ADb,
    server: &Server,
    user_id: &str,
    role: &Role,
) -> Result<Option<Lock>, Failure> {
    if role.permissions() & ADMINISTRATOR == 0 {
        return Ok(None);
    }
    let guild_id = server.id();
    let lock = search!(auto_mod_config::Entity => GuildId eq guild_id)
        .into_select()
        .into_partial_model::<Lock>()
        .one(db)
        .await?;
    let Some(lock) = lock.filter(|lock| lock.admin_lock_enabled) else {
        return Ok(None);
    };
    let is_held = !is_trusted(db, server, user_id).await?;
    Ok(is_held.then_some(lock))
}

/// Asks that `target_id` be given the role, instead of giving it.
pub async fn ask_for(
    engine: &AEngine,
    server: &Server,
    lock: &Lock,
    by: &Person,
    role: &Role,
    target_id: &str,
) -> Result<(), DbErr> {
    let request = ActiveModel {
        guild_id: Set(server.id().to_string()),
        kind: Set(Kind::MemberRoleGrant),
        target_role_id: Set(Some(role.id.clone())),
        target_role_name: Set(Some(role.name.clone())),
        target_member_id: Set(Some(target_id.to_string())),
        requested_permission_bits: Set(role.permissions().to_string()),
        requested_by_user_id: Set(by.id.clone()),
        requested_by_tag: Set(Some(by.tag.clone())),
        requested_via: Set(BY_COMMAND.to_string()),
        ..Default::default()
    };
    let request = request.insert(&engine.db).await?;
    let lang = language::spoken_on(&engine.db, server.id()).await;
    if let Err(error) = tell_channel(&engine.db, server, lock, &request, lang).await {
        let request_id = &request.id;
        tracing::error!(?error, request_id, "demande non annoncée au staff");
    }
    tell_deciders(engine, server, lock, &request, lang).await;
    Ok(())
}

/// Posts the request where the server follows its lock, and keeps where it is.
async fn tell_channel(
    db: &ADb,
    server: &Server,
    lock: &Lock,
    request: &Model,
    lang: Lang,
) -> Result<(), Failure> {
    let chosen = lock.admin_lock_notify_channel_id.as_deref();
    let Some(channel_id) = channel_for(db, server.id(), EVENT, chosen).await? else {
        return Ok(());
    };
    let message_id = post(&channel_id, &written(server, request, lang)).await?;
    let place = ActiveModel {
        id: Set(request.id.clone()),
        staff_channel_id: Set(Some(channel_id)),
        staff_message_id: Set(Some(message_id)),
        ..Default::default()
    };
    place.update(db).await?;
    Ok(())
}

/// Writes in private to the owner and to those the lock trusts.
async fn tell_deciders(
    engine: &AEngine,
    server: &Server,
    lock: &Lock,
    request: &Model,
    lang: Lang,
) {
    let trusted = lock.admin_lock_security_role_ids.as_deref().unwrap_or(&[]);
    let mut deciders = vec![server.owner_id().to_string()];
    if !trusted.is_empty() {
        match server::all_members(server.id()).await {
            Ok(members) => {
                let others = members.iter().filter(|member| {
                    !member.user.bot
                        && !server.is_owner(member)
                        && trusted.iter().any(|role| member.has_role(role))
                });
                deciders.extend(others.map(|member| member.id().to_string()));
            }
            Err(error) => tracing::warn!(%error, "rôles de sécurité du verrou non prévenus"),
        }
    }
    let mut copies = Vec::new();
    for user_id in deciders {
        let message = written(server, request, lang);
        match tell_and_locate(&user_id, message, &server.name).await {
            Ok(copy) => copies.push(copy),
            // Closed to private messages.
            Err(refusal) => {
                let why = refusal.in_full();
                tracing::debug!(%why, user_id, "demande non envoyée en privé");
            }
        }
    }
    private_copies::remember(engine, &request.id, copies).await;
}
