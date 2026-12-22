//! What the bot and the dashboard agree on about a menu of roles, as
//! `packages/contracts/src/types/reactionRoles.ts`.
use std::collections::HashMap;

use super::saved::{BotRoleAccess, MenuOption};
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    translated_texts::{text, text_with},
};

pub const TOGGLE: &str = "toggle";
pub const ADD_ONLY: &str = "add_only";
pub const EXCLUSIVE: &str = "exclusive";
/// The three answers to how many roles a member may take, as the form offers them.
pub const MENU_MODES: [&str; 3] = [TOGGLE, EXCLUSIVE, ADD_ONLY];
pub const STYLES: [(&str, &str); 4] = [
    ("secondary", "reaction_roles_style_secondary_label"),
    ("primary", "reaction_roles_style_primary_label"),
    ("success", "reaction_roles_style_success_label"),
    ("danger", "reaction_roles_style_danger_label"),
];
/// Discord's limit for the text of a button.
pub const LONGEST_LABEL: usize = 80;
/// The bar of the embed when the staff picked no color.
pub const USUAL_COLOR: &str = "#5865F2";

/// A mode that isn't one counts as `toggle`.
pub fn menu_mode(saved: Option<&str>) -> &'static str {
    match saved {
        Some(ADD_ONLY) => ADD_ONLY,
        Some(EXCLUSIVE) => EXCLUSIVE,
        _ => TOGGLE,
    }
}

/// The mode written on a button; none when it follows its menu.
pub fn own_mode(saved: Option<&str>) -> Option<&'static str> {
    match saved {
        Some(TOGGLE) => Some(TOGGLE),
        Some(ADD_ONLY) => Some(ADD_ONLY),
        _ => None,
    }
}

/// What a second click on a button does. In a menu of one role only, it always
/// takes the role back.
fn second_click(button: Option<&str>, menu: &'static str) -> &'static str {
    if menu == EXCLUSIVE {
        TOGGLE
    } else {
        own_mode(button).unwrap_or(menu)
    }
}

pub fn style(saved: Option<&str>) -> &'static str {
    STYLES
        .iter()
        .map(|(name, _)| *name)
        .find(|name| saved == Some(name))
        .unwrap_or(STYLES[0].0)
}

pub fn mode_label(mode: &str) -> String {
    match mode {
        ADD_ONLY => text("reaction_roles_mode_add_only_label"),
        EXCLUSIVE => text("reaction_roles_mode_exclusive_label"),
        _ => text("reaction_roles_mode_toggle_label"),
    }
}

pub fn mode_description(mode: &str) -> String {
    match mode {
        ADD_ONLY => text("reaction_roles_mode_add_only_desc"),
        EXCLUSIVE => text("reaction_roles_mode_exclusive_desc"),
        _ => text("reaction_roles_mode_toggle_desc"),
    }
}

pub fn mode_icon(mode: &str) -> &'static str {
    match mode {
        ADD_ONLY => "lock",
        EXCLUSIVE => "check-circle",
        _ => "settings",
    }
}

/// The text the bot writes under the title when the staff wrote none.
pub fn usual_description(mode: &'static str, buttons: &[MenuOption]) -> String {
    if mode == EXCLUSIVE {
        return text("reaction_roles_preview_subtitle_exclusive");
    }
    let mut clicks = buttons
        .iter()
        .map(|button| second_click(button.mode.as_deref(), mode));
    let first = clicks.next();
    if clicks.any(|click| Some(click) != first) {
        text("reaction_roles_preview_subtitle_mixed")
    } else if first == Some(ADD_ONLY) {
        text("reaction_roles_preview_subtitle_add_only")
    } else {
        text("reaction_roles_preview_subtitle")
    }
}

/// The text of a button followed by how many members have its role, shortened
/// so that Discord takes it.
pub fn label_with_count(label: &str, count: Option<i64>) -> String {
    let Some(count) = count else {
        return label.to_string();
    };
    let counted = format!(" · {count}");
    let kept = LONGEST_LABEL.saturating_sub(counted.chars().count());
    label.chars().take(kept).chain(counted.chars()).collect()
}

/// A role of the server the staff may pick: those of an integration are left out.
pub struct Role {
    pub id: String,
    pub name: String,
    pub position: i64,
}

/// What the page knows of the server.
pub struct Known {
    pub roles: Vec<Role>,
    pub channels: Vec<Choice>,
    pub access: Option<BotRoleAccess>,
    pub counts: HashMap<String, i64>,
}

impl Known {
    pub fn role(&self, id: &str) -> Option<&Role> {
        self.roles.iter().find(|role| role.id == id)
    }

    pub fn role_name(&self, id: &str) -> String {
        match self.role(id) {
            Some(role) => format!("@{}", role.name),
            None => text_with("reaction_roles_role_unknown", &[("id", id)]),
        }
    }

    pub fn channel_name(&self, id: &str) -> String {
        match self.channels.iter().find(|channel| channel.id == id) {
            Some(channel) => channel.name.clone(),
            None => text_with("reaction_roles_channel_unknown", &[("id", id)]),
        }
    }

    /// Why the bot can't give the role `id`, as the contracts' `roleBlocker`.
    /// Nothing is said before the server is known: every role would look deleted.
    pub fn blocker(&self, id: &str) -> Option<String> {
        let access = self.access?;
        if id.is_empty() || self.roles.is_empty() {
            return None;
        }
        let Some(role) = self.role(id) else {
            return Some(text("reaction_roles_blocked_missing"));
        };
        if !access.can_manage_roles {
            Some(text("reaction_roles_blocked_no_permission"))
        } else if role.position >= access.top_position {
            // Discord only lets the bot give the roles under its highest one.
            Some(text("reaction_roles_blocked_too_high"))
        } else {
            None
        }
    }
}
