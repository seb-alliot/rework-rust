//! The roles of the server the bot can't handle, and why, as `RoleHierarchy.svelte`:
//! the page asks for them once it is open.
use runique::prelude::*;

use super::PATH;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_raid_protection::role_hierarchy::{self, Hierarchy, Missing, Reason};
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/_role_hierarchy.html";

const TEXTS: &[&str] = &[
    "common_refresh",
    "rhx_all_reachable",
    "rhx_blocks_sanctions",
    "rhx_desc",
    "rhx_fix_hint",
    "rhx_load_failed",
    "rhx_missing_title",
    "rhx_title",
];

fn reason_text(reason: Reason) -> String {
    text(match reason {
        Reason::AboveBot => "rhx_reason_above_bot",
        Reason::BotTopRole => "rhx_reason_bot_top_role",
        Reason::BotManaged => "rhx_reason_bot_managed",
        Reason::Booster => "rhx_reason_booster",
        Reason::Integration => "rhx_reason_integration",
    })
}

#[derive(Serialize)]
struct ShownHierarchy {
    /// The permissions the bot lacks, said in one text.
    missing: Option<String>,
    /// Its highest role, and how many members are out of its reach.
    bot: Option<String>,
    blocked: Vec<ShownRole>,
}

#[derive(Serialize)]
struct ShownRole {
    name: String,
    /// `None` for a role without one.
    color: Option<String>,
    members: String,
    reasons: Vec<String>,
    blocks_sanctions: bool,
}

/// What `TEMPLATE` shows.
#[derive(Serialize)]
struct RoleHierarchyPart {
    address: String,
    shown: Option<ShownHierarchy>,
    /// Why there is nothing to show.
    failure: Option<String>,
    text: &'static Texts,
}

pub async fn role_hierarchy(visit: Visit) -> Result<Response, Failure> {
    let read = role_hierarchy::of_server(&visit.engine().db, &visit.member).await;
    let (hierarchy, failure) = match read {
        Ok(hierarchy) => (Some(hierarchy), None),
        Err(why) => {
            let why = why.said().unwrap_or_else(|| text("rhx_load_failed"));
            (None, Some(why))
        }
    };
    let part = RoleHierarchyPart {
        address: link_to(visit.guild_id(), &format!("{PATH}/hierarchy")),
        shown: hierarchy.map(shown_hierarchy),
        failure,
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "hierarchy", &part).await)
}

fn shown_hierarchy(hierarchy: Hierarchy) -> ShownHierarchy {
    let bot = hierarchy.bot.map(|bot| {
        let reach = if hierarchy.members_complete {
            "rhx_unsanctionable"
        } else {
            "rhx_unsanctionable_partial"
        };
        format!(
            "{} {}",
            text_with("rhx_bot_role", &[("role", &bot.role_name)]),
            told(reach, hierarchy.unsanctionable_members.to_string()),
        )
    });
    let blocked = hierarchy.blocked.into_iter().map(|role| ShownRole {
        color: (role.color != 0).then(|| format!("#{:06x}", role.color)),
        members: told("rhx_members", role.member_count.to_string()),
        reasons: role.reasons.into_iter().map(reason_text).collect(),
        blocks_sanctions: role.blocks_sanctions,
        name: role.name,
    });
    ShownHierarchy {
        missing: missing_text(&hierarchy.missing),
        bot,
        blocked: blocked.collect(),
    }
}

fn missing_text(missing: &Missing) -> Option<String> {
    let names: Vec<String> = [
        (missing.manage_roles, "rhx_perm_manage_roles"),
        (missing.ban, "rhx_perm_ban"),
        (missing.kick, "rhx_perm_kick"),
        (missing.timeout, "rhx_perm_timeout"),
    ]
    .into_iter()
    .filter(|(is_missing, _)| *is_missing)
    .map(|(_, name)| text(name))
    .collect();
    (!names.is_empty()).then(|| text_with("rhx_missing_desc", &[("perms", &names.join(", "))]))
}

fn told(name: &str, count: String) -> String {
    text_with(name, &[("count", &count)])
}
