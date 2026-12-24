//! `POST /dashboard/{guild_id}/reaction-roles/menus/…`: a message whose buttons give a
//! role. The bot posts it and holds the limits (`/reaction-roles`); it takes the whole
//! list of buttons, which are saved with the form.
use runique::prelude::{
    serde_json::{self, Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{
    ON, id_sent, ids_sent, several_ids, toggle, written,
};

/// The bot's own limit.
pub const MOST_BUTTONS: usize = 20;
/// Discord's limit for the text of a button.
pub const LONGEST_LABEL: usize = 80;
/// The buttons, by their number, in the order of the message.
const ORDER: &str = "button";
const PARTS: [&str; 6] = ["emoji", "label", "roleId", "newRole", "style", "mode"];
const TEXTS: [&str; 5] = [
    "title",
    "description",
    "channelId",
    "buttonMode",
    "embedColor",
];
const COUNTS: &str = "showCounts";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct RoleMenu {
    pub form: Forms,
}

/// The name of a field of the button `at`.
fn button_field(at: &str, part: &str) -> String {
    format!("button_{at}_{part}")
}

/// The first number no button `written` in the page has.
pub fn free_button(written: &StrMap) -> Option<usize> {
    (0..MOST_BUTTONS)
        .find(|at| !written.contains_key(&button_field(&ToString::to_string(at), "label")))
}

impl RoleMenu {
    pub const NAME: &'static str = "role_menu";

    /// `role_name`: the name of a role of the server, the text of a button left without.
    pub fn body(&self, role_name: impl Fn(&str) -> Option<String>) -> Value {
        let form = &self.form;
        let mode = written(form, "buttonMode");
        let buttons: Vec<Value> = ids_sent(form, ORDER)
            .iter()
            .map(|at| self.button(at, mode, &role_name))
            .collect();
        json!({
            "title": written(form, "title"),
            "description": id_sent(form, "description"),
            "showCounts": written(form, COUNTS) == ON,
            "embedColor": id_sent(form, "embedColor"),
            "channelId": written(form, "channelId"),
            "buttonMode": mode,
            "options": buttons,
        })
    }

    fn button(&self, at: &str, mode: &str, role_name: impl Fn(&str) -> Option<String>) -> Value {
        let sent = |part: &str| written(&self.form, &button_field(at, part));
        let role = sent("roleId");
        // A role a preset proposed, made when the menu is published.
        let new_role = Some(sent("newRole")).filter(|_| role.is_empty());
        let new_role = new_role.and_then(|role| serde_json::from_str::<Value>(role).ok());
        let label = match (sent("label"), &new_role) {
            ("", Some(role)) => role["name"].as_str().unwrap_or_default().to_string(),
            ("", None) => role_name(role).unwrap_or_default(),
            (label, _) => label.to_string(),
        };
        let label: String = label.chars().take(LONGEST_LABEL).collect();
        let mut button = json!({ "emoji": sent("emoji"), "label": label, "roleId": role });
        if let Some(role) = new_role {
            button["newRole"] = role;
        }
        // A menu of one role only has no mode by button.
        let own_mode = sent("mode");
        if !own_mode.is_empty() && mode != "exclusive" {
            button["mode"] = json!(own_mode);
        }
        let style = sent("style");
        if style != "secondary" {
            button["style"] = json!(style);
        }
        button
    }
}

impl FormAccess for RoleMenu {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in TEXTS {
            form.field(&TextField::plaintext(name));
        }
        toggle(form, COUNTS);
        several_ids(form, ORDER);
        for at in 0..MOST_BUTTONS {
            for part in PARTS {
                let name = button_field(&ToString::to_string(&at), part);
                form.field(&TextField::plaintext(&name));
            }
        }
    }
}

impl RuniqueForm for RoleMenu {}
