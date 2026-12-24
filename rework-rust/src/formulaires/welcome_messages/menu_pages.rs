//! `POST /dashboard/{guild_id}/announcement/thread/pages/save`: the choices of the menu
//! that closes the thread. The bot replaces them all at once
//! (`PUT /welcome-thread/pages`), and judges the roles that replace one another by the
//! whole list: they are saved together.
use std::collections::{BTreeMap, BTreeSet};

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::row_field;
use form_shared::settings_parts::{ids_sent, several_ids};

/// The choices, by their number, in the order of the menu.
const ORDER: &str = "page";

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct MenuPages {
    pub form: Forms,
}

/// The roles that replace one another, with the name of their group.
type Groups = BTreeMap<String, (String, BTreeSet<String>)>;

fn field_error(name: &str) -> String {
    t(&format!("dashboard.announcements_thread_page_{name}_error")).into_owned()
}

impl MenuPages {
    pub const NAME: &'static str = "menu_pages";

    /// What the bot reads, or why it can't be saved. `sent`: everything the form
    /// holds, for the choices. `channel_link`: before the id of a channel, the
    /// address Discord opens it at.
    pub fn body(&self, sent: &StrMap, channel_link: &str) -> Result<Value, String> {
        let mut groups = Groups::new();
        let mut pages = Vec::new();
        for at in ids_sent(&self.form, ORDER) {
            pages.push(page(sent, &at, channel_link, &mut groups)?);
        }
        let alone = groups.into_values().find(|(_, roles)| roles.len() < 2);
        if let Some((group, _)) = alone {
            return Err(field_error("exclusive_min_roles").replace("{groupName}", &group));
        }
        Ok(json!({ "pages": pages }))
    }
}

fn page(sent: &StrMap, at: &str, channel_link: &str, groups: &mut Groups) -> Result<Value, String> {
    let part = |name: &str| row_field(sent, ORDER, at, name);
    let or_none = |name: &str| Some(part(name)).filter(|text| !text.is_empty());
    let kind = part("actionType");
    let role = or_none("roleId").filter(|_| kind == "ROLE");
    let link = match (part("linkMode"), or_none("linkChannelId")) {
        ("channel", channel) => channel.map(|id| format!("{channel_link}{id}")),
        _ => or_none("linkAddress").map(str::to_string),
    };
    let link = link.filter(|_| kind == "LINK");
    let is_exclusive = kind == "ROLE" && part("roleAction") == "EXCLUSIVE";
    let group = part("roleGroup").split_whitespace().collect::<Vec<_>>();
    let group = is_exclusive.then(|| group.join(" "));

    if part("label").is_empty() {
        return Err(field_error("missing_label"));
    }
    if kind == "EMBED" && (part("embedTitle").is_empty() || part("embedDescription").is_empty()) {
        return Err(field_error("embed_missing_fields"));
    }
    if kind == "ROLE" && role.is_none() {
        return Err(field_error("role_missing"));
    }
    if let (Some(group), Some(role)) = (&group, role) {
        if group.is_empty() {
            return Err(field_error("exclusive_missing_group"));
        }
        let known = groups
            .entry(group.to_lowercase())
            .or_insert_with(|| (group.clone(), BTreeSet::new()));
        known.1.insert(role.to_string());
    }
    if kind == "LINK" && link.is_none() {
        return Err(field_error("link_missing"));
    }
    let mut page = json!({
        "label": part("label"),
        "emoji": or_none("emoji"),
        "summary": or_none("summary"),
        "actionType": kind,
        "roleId": role,
        "roleAction": part("roleAction"),
        "roleGroup": group,
        "linkUrl": link,
    });
    page["embedTitle"] = json!(part("embedTitle"));
    page["embedDescription"] = json!(part("embedDescription"));
    page["embedColor"] = json!(part("embedColor"));
    page["embedImageUrl"] = json!(or_none("embedImageUrl"));
    page["embedThumbnailUrl"] = json!(or_none("embedThumbnailUrl"));
    Ok(page)
}

impl FormAccess for MenuPages {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        several_ids(form, ORDER);
    }
}

impl RuniqueForm for MenuPages {}
