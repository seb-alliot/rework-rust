//! The role given to those who show the tag of the server beside their name, and taken back
//! when they stop.
// Bot: tagRoleService.ts.
use runique::{prelude::*, sea_orm::DerivePartialModel, translation::Lang};
use twilight_model::gateway::event::Event;

use crate::refused;
use base_discord::{
    DiscordError,
    members::roles,
    rights::{permissions::MANAGE_ROLES, reach::BotReach},
    server_content::server::{self, Member},
};
use discord_shared::{failures::Failed, module::Heard};
use entities_protection::raid_protection_config::Entity;
use guild_core::language;
use guild_moderation::bot_texts::said;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Settings {
    tag_role_enabled: bool,
    tag_role_id: Option<String>,
}

/// How many were given the role, and how many lost it.
#[derive(Default)]
pub struct Rescanned {
    pub given: usize,
    pub taken: usize,
}

/// The role; `None` where it isn't used.
async fn role_of(db: &ADb, guild_id: &str) -> Result<Option<String>, DbErr> {
    let settings = search!(Entity => GuildId eq guild_id)
        .into_select()
        .into_partial_model::<Settings>()
        .one(db)
        .await?;
    let settings = settings.filter(|settings| settings.tag_role_enabled);
    let role_id = settings.and_then(|settings| settings.tag_role_id);
    Ok(role_id.filter(|id| !id.is_empty()))
}

/// Whether the role must be given (`true`) or taken back; `None` when all is right.
fn change_needed(guild_id: &str, member: &Member, role_id: &str) -> Option<bool> {
    let shown = member.user.server_tag();
    let has_tag = shown.is_some_and(|(server_id, _, _)| server_id == guild_id);
    (!member.user.bot && has_tag != member.has_role(role_id)).then_some(has_tag)
}

async fn put_right(
    guild_id: &str,
    user_id: &str,
    role_id: &str,
    is_given: bool,
    lang: Lang,
) -> Result<(), DiscordError> {
    if is_given {
        let reason = said(lang, "x8_tagrole_added_reason", &[]);
        roles::give(guild_id, user_id, role_id, &reason).await
    } else {
        let reason = said(lang, "x8_tagrole_removed_reason", &[]);
        roles::take(guild_id, user_id, role_id, &reason).await
    }
}

/// Discord tells of a tag put on or taken off as of any other change of the member.
pub async fn on_member_change(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MemberUpdate(update)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if update.user.bot {
        return Ok(());
    }
    let db = &heard.engine.db;
    let Some(role_id) = role_of(db, guild_id).await? else {
        return Ok(());
    };
    // The member as described everywhere else.
    let described = serde_json::to_value(&**update).and_then(serde_json::from_value::<Member>);
    let member = match described {
        Ok(member) => member,
        Err(error) => {
            tracing::error!(%error, guild_id, "membre modifié illisible");
            return Ok(());
        }
    };
    let Some(is_given) = change_needed(guild_id, &member, &role_id) else {
        return Ok(());
    };
    let reach = BotReach::on(guild_id).await.map_err(refused)?;
    if !reach.has(MANAGE_ROLES) {
        return Ok(());
    }
    let lang = language::spoken_on(db, guild_id).await;
    let put = put_right(guild_id, member.id(), &role_id, is_given, lang).await;
    put.map_err(refused)
}

/// Goes through all the members; `None` where the role isn't used.
pub async fn rescan(db: &ADb, guild_id: &str) -> Result<Option<Rescanned>, Failed> {
    let Some(role_id) = role_of(db, guild_id).await? else {
        return Ok(None);
    };
    let mut done = Rescanned::default();
    let reach = BotReach::on(guild_id).await.map_err(refused)?;
    if !reach.has(MANAGE_ROLES) {
        return Ok(Some(done));
    }
    let lang = language::spoken_on(db, guild_id).await;
    let members = server::ask_members(guild_id).await.map_err(refused)?;
    for member in &members {
        let Some(is_given) = change_needed(guild_id, member, &role_id) else {
            continue;
        };
        let user_id = member.id();
        match put_right(guild_id, user_id, &role_id, is_given, lang).await {
            Ok(()) if is_given => done.given += 1,
            Ok(()) => done.taken += 1,
            Err(error) => {
                tracing::error!(%error, guild_id, user_id, "rôle de tag non synchronisé");
            }
        }
    }
    Ok(Some(done))
}
