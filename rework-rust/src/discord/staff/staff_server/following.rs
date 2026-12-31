//! The roles paired by a link follow their member from one server to the other, as they
//! change and on arrival.
// Bot: staffServerService.ts, `syncMemberRoles` and `syncMemberOnJoin`.
use runique::{prelude::*, translation::Lang};
use twilight_model::{gateway::event::Event, user::User};

use base_database::db::now;
use base_discord::{
    requests::messages::{Author, Embed, Message, post},
    server_content::{
        channels::to_write_in,
        server::{self, Member},
    },
};
use base_memory::short_memory::ShortMemory;
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    messages::described::AsDescribed,
    module::Heard,
    screens::panels::PRIMARY,
    sending::calls::tag_of,
    server::members_before::{changed, missing_from},
};
use entities_team::{staff_server_link as link, staff_server_link::StaffServerSyncMode};
use guild_core::language;
use guild_raid_protection::arrivals::admitted;
use guild_staff_server::role_sync::{Pairs, RoleCopy, links_around};

use crate::{joining_staff, leaving_staff};

type Links = Vec<(link::Model, Pairs)>;

/// How long the links of a server are believed without reading them again.
const FRESH_FOR: Duration = Duration::from_secs(10);

static KNOWN: LazyLock<ShortMemory<Links>> = LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

async fn links_of(heard: &Heard, guild_id: &str) -> Result<Arc<Links>, DbErr> {
    KNOWN
        .recent(guild_id, links_around(&heard.engine.db, guild_id))
        .await
}

pub async fn on_change(heard: &Heard) -> Result<(), Failed> {
    let (Event::MemberUpdate(update), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    let user = &update.user;
    if user.bot {
        return Ok(());
    }
    let Some((was, is)) = changed(heard, update).await else {
        return Ok(());
    };
    let added = missing_from(&was.roles, &is.roles);
    let removed = missing_from(&is.roles, &was.roles);
    let changed = [added, removed].concat();
    if changed.is_empty() {
        return Ok(());
    }

    let (was, is) = (written(&was.roles), written(&is.roles));
    for (link, pairs) in links_of(heard, guild_id).await?.iter() {
        let is_main = link.main_guild_id == *guild_id;
        if is_main {
            let has_one = |roles: &[String]| {
                let mut paired = pairs.iter().filter_map(|(main, _)| main.as_ref());
                paired.any(|role_id| roles.contains(role_id))
            };
            match (has_one(&was), has_one(&is)) {
                (false, true) => joining_staff::invite(heard, link, user).await,
                (true, false) => leaving_staff::tell(heard, link, user).await,
                _ => {}
            }
        }
        let copy = RoleCopy::of(link, pairs, !is_main);
        if !copies_from(&link.sync_mode, is_main) || !copy.copies_one_of(&changed) {
            continue;
        }
        let moved = Moved {
            user,
            source_id: guild_id,
            roles: &is,
            changed: &changed,
        };
        if let Err(failure) = follow(heard, link, &copy, &moved).await {
            let link_id = &link.id;
            tracing::error!(%failure, guild_id, link_id, "rôles du staff non suivis");
        }
    }
    Ok(())
}

fn written(roles: &[u64]) -> Vec<String> {
    roles.iter().map(ToString::to_string).collect()
}

/// Whether the roles of this side go to the other.
fn copies_from(mode: &StaffServerSyncMode, is_main: bool) -> bool {
    match mode {
        StaffServerSyncMode::Bidirectional => true,
        StaffServerSyncMode::MainToStaff => is_main,
        StaffServerSyncMode::StaffToMain => !is_main,
    }
}

/// A member whose roles changed.
struct Moved<'a> {
    user: &'a User,
    /// The server it happened on.
    source_id: &'a str,
    /// Their roles there now.
    roles: &'a [String],
    /// Those they just got or lost.
    changed: &'a [String],
}

async fn follow(
    heard: &Heard,
    link: &link::Model,
    copy: &RoleCopy,
    moved: &Moved<'_>,
) -> Result<(), Failed> {
    let user_id = moved.user.id.to_string();
    let target_id = copy.target_id();
    let target = server::server(target_id).await?;
    let member = server::ask_member(target_id, &user_id).await?;
    let (Some(target), Some(member)) = (target.as_ref(), member) else {
        return Ok(());
    };
    let has = |role_id: &str| moved.roles.iter().any(|id| id == role_id);
    let from_main = link.main_guild_id == moved.source_id;
    let lang = language::spoken_on(&heard.engine.db, target_id).await;

    let mut done = Vec::new();
    for (role_id, is_given) in copy.changes(target, has, &member) {
        // The simple role stands for the whole staff, on its own server only.
        let is_simple = copy.is_simple_role(role_id);
        if !(copy.stands_for_one_of(role_id, moved.changed) || is_simple && from_main) {
            continue;
        }
        let (reason, told) = match (is_simple, is_given) {
            (true, true) => ("x9_ss_reason_simple_add", None),
            (true, false) => ("x9_ss_reason_simple_remove", None),
            (false, true) => ("x9_ss_reason_auto_sync", Some("x9_ss_action_role_added")),
            (false, false) => ("x9_ss_reason_auto_sync", Some("x9_ss_action_role_removed")),
        };
        let reason = said(lang, reason);
        if let Err(error) = copy.set(&user_id, role_id, is_given, &reason).await {
            tracing::warn!(%error, user_id, role_id, target_id, "rôle du staff non suivi");
            continue;
        }
        if let (Some(told), Some(role)) = (told, target.role(role_id)) {
            done.push(said_with(lang, told, &[("name", &role.name)]));
        }
    }
    if !done.is_empty() {
        write_down(heard, link, moved, &target.name, &done).await;
    }
    Ok(())
}

/// In the journals of the link: what followed the member.
async fn write_down(
    heard: &Heard,
    link: &link::Model,
    moved: &Moved<'_>,
    target: &str,
    done: &[String],
) {
    let lang = language::spoken_on(&heard.engine.db, moved.source_id).await;
    let source = name_of(moved.source_id).await;
    let embed = journal_card(lang, link, moved, &source, target, &done.join("\n"));
    let message = Message::embed(embed);
    let journals = [
        (&link.main_guild_id, &link.main_log_channel_id),
        (&link.staff_guild_id, &link.staff_log_channel_id),
    ];
    for (guild_id, channel_id) in journals {
        if let Some(channel_id) = channel_id {
            write_in(guild_id, channel_id, &message).await;
        }
    }
}

fn journal_card(
    lang: Lang,
    link: &link::Model,
    moved: &Moved<'_>,
    source: &str,
    target: &str,
    actions: &str,
) -> Embed {
    let (user, user_id) = (moved.user, moved.user.id.to_string());
    let shown = user.global_name.as_deref().unwrap_or(&user.name);
    let tag = tag_of(user);
    let values = [
        ("tag", tag.as_str()),
        ("id", &user_id),
        ("source", source),
        ("target", target),
        ("actions", actions),
    ];
    Embed {
        author: Some(Author {
            name: said_with(lang, "x9_ss_synclog_author", &[("name", shown)]),
            url: None,
        }),
        description: Some(said_with(lang, "x9_ss_synclog_desc", &values)),
        color: PRIMARY,
        footer: Some(format!("StaffServer Link • {}", link.sync_mode.db_value())),
        timestamp: iso_date(&now()),
        ..Embed::default()
    }
}

/// The name of a server, its identifier when Discord doesn't tell.
pub async fn name_of(guild_id: &str) -> String {
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    server.map_or(guild_id, |server| &server.name).to_string()
}

/// In a journal of the server: one that is gone, or closed to the bot, is only logged.
pub async fn write_in(guild_id: &str, channel_id: &str, message: &Message) {
    let written = match to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => post(channel_id, message).await.map(|_| ()),
        Ok(None) => Ok(()),
        Err(error) => Err(error),
    };
    if let Err(error) = written {
        tracing::warn!(%error, guild_id, channel_id, "journal du serveur staff non écrit");
    }
}

/// Who arrives gets at once the roles they are due by those of the other server.
pub async fn on_arrival(heard: &Heard) -> Result<(), Failed> {
    let (Event::MemberAdd(add), Some(guild_id)) = (&heard.event, &heard.guild_id) else {
        return Ok(());
    };
    if add.user.bot {
        return Ok(());
    }
    let links = links_of(heard, guild_id).await?;
    if links.is_empty() {
        return Ok(());
    }
    let Some(member) = add.member.as_described::<Member>() else {
        return Err(Failed::Undelivered("membre arrivé illisible"));
    };
    if !admitted(&heard.engine, guild_id, &member).await {
        return Ok(());
    }
    for (link, pairs) in links.iter() {
        let is_main = link.main_guild_id == *guild_id;
        if !copies_from(&link.sync_mode, !is_main) {
            continue;
        }
        let copy = RoleCopy::of(link, pairs, is_main);
        let other_id = if is_main {
            &link.staff_guild_id
        } else {
            &link.main_guild_id
        };
        if let Err(failure) = give_due(heard, &copy, other_id, &member).await {
            let link_id = &link.id;
            tracing::error!(%failure, guild_id, link_id, "rôles du staff non donnés à l'arrivée");
        }
    }
    Ok(())
}

async fn give_due(
    heard: &Heard,
    copy: &RoleCopy,
    other_id: &str,
    member: &Member,
) -> Result<(), Failed> {
    let Some(there) = server::ask_member(other_id, member.id()).await? else {
        return Ok(());
    };
    let guild_id = copy.target_id();
    let server = server::server(guild_id).await?;
    let Some(server) = server.as_ref() else {
        return Ok(());
    };
    let lang = language::spoken_on(&heard.engine.db, guild_id).await;
    let due = copy.changes(server, |role_id| there.has_role(role_id), member);
    for (role_id, _) in due.into_iter().filter(|(_, is_given)| *is_given) {
        let reason = if copy.is_simple_role(role_id) {
            "x9_ss_reason_simple_join"
        } else {
            "x9_ss_reason_sync_join"
        };
        let reason = said(lang, reason);
        if let Err(error) = copy.set(member.id(), role_id, true, &reason).await {
            let user_id = member.id();
            tracing::warn!(%error, user_id, role_id, guild_id, "rôle du staff non donné à l'arrivée");
        }
    }
    Ok(())
}
