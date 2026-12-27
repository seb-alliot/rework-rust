//! The roles given without anyone asking: on arrival, for wearing the tag of
//! the server, or for a word in a status.
use runique::prelude::*;

use super::answer::{Messages, Shield};
use tools::{
    forms::form_choices::{Choice, Select, SelectOption, with_missing_choices},
    writing::translated_texts::text,
};

/// What `components/welcome/auto_roles.html` shows.
#[derive(Serialize)]
pub struct AutoRoles {
    /// The three of them at a glance; `auto_roles.js` keeps them as the form says.
    rules: [Rule; 3],
    roles: Vec<Choice>,
    join_role_id: String,
    gives_for_tag: bool,
    tag_role_id: String,
    /// The role of the tag was only set in the protection of the server: it is
    /// offered here, to be saved.
    is_taken_over: bool,
    scans_statuses: bool,
    keyword: String,
    scope: Select,
    status_role_id: String,
    /// Passing every member again only means something with one of them on.
    may_rescan: bool,
}

#[derive(Serialize)]
struct Rule {
    /// `join`, `tag` or `status`.
    name: &'static str,
    label: String,
    is_on: bool,
    said: String,
}

pub fn load(saved: Messages, shield: Option<Shield>, roles: Vec<Choice>) -> AutoRoles {
    // A role is written without its `@` here.
    let roles: Vec<Choice> = roles
        .into_iter()
        .map(|role| Choice {
            name: role.name.trim_start_matches('@').to_string(),
            id: role.id,
        })
        .collect();
    let taken_over = shield
        .filter(|shield| shield.tag_role_enabled && !saved.tag_auto_role_enabled)
        .and_then(|shield| shield.tag_role_id)
        .filter(|id| !id.is_empty());
    let gives_for_tag = saved.tag_auto_role_enabled || taken_over.is_some();
    let tag_role_id = saved
        .tag_auto_role_id
        .clone()
        .or_else(|| taken_over.clone());
    let roles = with_missing_choices(
        roles,
        &[
            &saved.join_role_id,
            &tag_role_id,
            &saved.status_scan_role_id,
        ],
        "",
    );
    let named = |id: &Option<String>| {
        roles
            .iter()
            .find(|role| Some(&role.id) == id.as_ref())
            .map_or_else(
                || text("announcements_autorole_overview_on"),
                |role| role.name.clone(),
            )
    };
    let rule = |name, label: &str, is_on: bool, role: &Option<String>| Rule {
        name,
        label: text(label),
        is_on,
        said: if is_on {
            named(role)
        } else {
            text("announcements_autorole_overview_off")
        },
    };
    let has = |id: &Option<String>| id.as_ref().is_some_and(|id| !id.is_empty());
    AutoRoles {
        rules: [
            rule(
                "join",
                "announcements_autorole_join_title",
                has(&saved.join_role_id),
                &saved.join_role_id,
            ),
            rule(
                "tag",
                "announcements_autorole_tag_title",
                gives_for_tag && has(&tag_role_id),
                &tag_role_id,
            ),
            rule(
                "status",
                "announcements_autorole_status_title",
                saved.status_scan_enabled,
                // Without a role of its own, the status gives that of the tag.
                if has(&saved.status_scan_role_id) {
                    &saved.status_scan_role_id
                } else {
                    &tag_role_id
                },
            ),
        ],
        join_role_id: saved.join_role_id.unwrap_or_default(),
        gives_for_tag,
        is_taken_over: taken_over.is_some(),
        scans_statuses: saved.status_scan_enabled,
        keyword: saved.status_scan_keyword.unwrap_or_default(),
        scope: scope_choice(saved.status_scan_scope.as_deref()),
        status_role_id: saved.status_scan_role_id.unwrap_or_default(),
        may_rescan: saved.tag_auto_role_enabled || saved.status_scan_enabled,
        tag_role_id: tag_role_id.unwrap_or_default(),
        roles,
    }
}

/// Where the word is looked for.
fn scope_choice(saved: Option<&str>) -> Select {
    let scope = saved.unwrap_or("STATUS");
    Select {
        name: "statusScanScope",
        label: text("announcements_autorole_status_scope_label"),
        options: vec![
            SelectOption::of(
                "STATUS",
                "announcements_autorole_status_scope_status",
                scope == "STATUS",
            ),
            SelectOption::of(
                "ACTIVITY",
                "announcements_autorole_status_scope_activity",
                scope == "ACTIVITY",
            ),
            SelectOption::of(
                "BOTH",
                "announcements_autorole_status_scope_both",
                scope == "BOTH",
            ),
        ],
    }
}
