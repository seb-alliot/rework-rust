//! The choices of the menu that closes the thread: a part of `WelcomeThread`. The roles
//! that replace one another are judged by the whole list.
use std::collections::{BTreeMap, BTreeSet};

use runique::{prelude::*, translation::t};

use super::{cut, not_saved, row_field};
use entities_servers::welcome_menu_page::ActiveModel;
use form_shared::settings_parts::{ids_sent, several_ids};

/// The choices, by their number, in the order of the menu.
const ORDER: &str = "page";
/// As many as Discord takes in a menu.
const MOST: usize = 25;
const LONGEST_GROUP: usize = 64;
const USUAL_COLOR: &str = "#5865F2";

/// A choice of the menu.
pub struct SentPage {
    /// The one it changes: the buttons of the messages already sent name it.
    pub id: Option<String>,
    pub row: ActiveModel,
}

/// The roles that replace one another, by their group.
#[derive(Default)]
pub struct Groups {
    /// The name of each as it was first written, and its roles.
    by_key: BTreeMap<String, (String, BTreeSet<String>)>,
    by_role: BTreeMap<String, String>,
}

/// Why a role can't be put in a group.
pub enum GroupProblem {
    Unnamed,
    TooLong,
    RoleInTwo,
}

impl Groups {
    /// Puts `role` in the group `name`. Gives the name the group has.
    pub fn add(&mut self, name: &str, role: &str) -> Result<String, GroupProblem> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            return Err(GroupProblem::Unnamed);
        }
        if name.chars().count() > LONGEST_GROUP {
            return Err(GroupProblem::TooLong);
        }
        let key = name.to_lowercase();
        let known = self.by_role.entry(role.to_string());
        if *known.or_insert_with(|| key.clone()) != key {
            return Err(GroupProblem::RoleInTwo);
        }
        let group = self.by_key.entry(key);
        let (name, roles) = group.or_insert_with(|| (name, BTreeSet::new()));
        roles.insert(role.to_string());
        Ok(name.clone())
    }

    /// The name of a group with nothing to replace: it holds a single role.
    pub fn with_one_role(self) -> Option<String> {
        let mut groups = self.by_key.into_values();
        groups
            .find(|(_, roles)| roles.len() < 2)
            .map(|(name, _)| name)
    }
}

fn why_not_grouped(problem: GroupProblem) -> String {
    match problem {
        GroupProblem::Unnamed => field_error("exclusive_missing_group"),
        GroupProblem::TooLong => t("api.welcome_thread_group_too_long").into_owned(),
        GroupProblem::RoleInTwo => t("api.welcome_thread_role_in_two_groups").into_owned(),
    }
}

fn field_error(name: &str) -> String {
    t(&format!("dashboard.announcements_thread_page_{name}_error")).into_owned()
}

pub(super) fn register(form: &mut Forms) {
    several_ids(form, ORDER);
}

/// The choices of the server `guild_id`, or why they can't be saved. `sent`: everything
/// the form holds. `channel_link`: before the id of a channel, the address Discord
/// opens it at.
pub(super) fn rows(
    form: &Forms,
    sent: &StrMap,
    channel_link: &str,
    guild_id: &str,
) -> Result<Vec<SentPage>, String> {
    let numbers = ids_sent(form, ORDER);
    if numbers.len() > MOST {
        return Err(not_saved());
    }
    let mut groups = Groups::default();
    let mut pages = Vec::new();
    for (order, at) in (0..).zip(numbers) {
        let mut page = page(sent, &at, channel_link, &mut groups)?;
        page.row.guild_id = Set(guild_id.to_string());
        page.row.order = Set(order);
        pages.push(page);
    }
    if let Some(group) = groups.with_one_role() {
        return Err(field_error("exclusive_min_roles").replace("{groupName}", &group));
    }
    Ok(pages)
}

fn page(
    sent: &StrMap,
    at: &str,
    channel_link: &str,
    groups: &mut Groups,
) -> Result<SentPage, String> {
    let part = |name: &str| row_field(sent, ORDER, at, name);
    let or_none = |name: &str| Some(part(name)).filter(|text| !text.is_empty());
    let kept = |name: &str, longest: usize| Set(or_none(name).map(|text| cut(text, longest)));
    let address = |name: &str| Set(or_none(name).map(str::to_string));
    let kind = match part("actionType") {
        kind @ ("ROLE" | "LINK") => kind,
        _ => "EMBED",
    };
    let role_action = match part("roleAction") {
        action @ ("REMOVE" | "TOGGLE" | "EXCLUSIVE") => action,
        _ => "ADD",
    };
    let role = or_none("roleId").filter(|_| kind == "ROLE");
    let link = match (part("linkMode"), or_none("linkChannelId")) {
        ("channel", channel) => channel.map(|id| format!("{channel_link}{id}")),
        _ => or_none("linkAddress").map(str::to_string),
    };
    let link = link.filter(|_| kind == "LINK");

    if part("label").is_empty() {
        return Err(field_error("missing_label"));
    }
    if kind == "EMBED" && (part("embedTitle").is_empty() || part("embedDescription").is_empty()) {
        return Err(field_error("embed_missing_fields"));
    }
    if kind == "ROLE" && role.is_none() {
        return Err(field_error("role_missing"));
    }
    if kind == "LINK" && link.is_none() {
        return Err(field_error("link_missing"));
    }
    let group = match role {
        Some(role) if role_action == "EXCLUSIVE" => {
            let group = groups.add(part("roleGroup"), role);
            Some(group.map_err(why_not_grouped)?)
        }
        _ => None,
    };
    Ok(SentPage {
        id: or_none("id").map(str::to_string),
        row: ActiveModel {
            label: Set(cut(part("label"), 80)),
            emoji: address("emoji"),
            summary: kept("summary", 100),
            action_type: Set(kind.to_string()),
            role_id: Set(role.map(str::to_string)),
            role_action: Set(role_action.to_string()),
            role_group: Set(group),
            link_url: Set(link),
            embed_title: kept("embedTitle", 256),
            embed_description: kept("embedDescription", 4096),
            embed_color: Set(or_none("embedColor").unwrap_or(USUAL_COLOR).to_string()),
            embed_image_url: address("embedImageUrl"),
            embed_thumbnail_url: address("embedThumbnailUrl"),
            ..Default::default()
        },
    })
}
