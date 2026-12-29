//! The dialog that adds or edits a category of the forum.
use runique::prelude::Serialize;

use crate::saved::{CatalogRole, ForumAnswer, ForumCategory};
use tools::writing::translated_texts::text;

#[derive(Serialize)]
pub(super) struct CategoryForm {
    title: String,
    path: String,
    is_new: bool,
    name: String,
    description: String,
    is_mirror: bool,
    channel_id: String,
    channels: Vec<ChannelChoice>,
    roles: Vec<RoleChoice>,
    /// The roles picked that the server no longer lists: sent back as they are.
    kept_role_ids: Vec<String>,
    staff_topics_only: bool,
}

#[derive(Serialize)]
struct ChannelChoice {
    id: String,
    label: String,
    is_closed: bool,
}

#[derive(Serialize)]
struct RoleChoice {
    id: String,
    name: String,
    /// Empty for the colour of the text.
    color: String,
    is_picked: bool,
}

pub(super) fn category_form(
    edited: Option<&ForumCategory>,
    answer: &ForumAnswer,
    roles: Vec<CatalogRole>,
) -> CategoryForm {
    let no_permission = text("ste_forum_channel_no_perm");
    CategoryForm {
        title: text(if edited.is_some() {
            "ste_forum_edit"
        } else {
            "ste_forum_add"
        }),
        path: match edited {
            Some(category) => format!(
                "/forum/categories/{}/change",
                runique::urlencoding::encode(&category.id)
            ),
            None => "/forum/categories/add".to_string(),
        },
        is_new: edited.is_none(),
        name: edited
            .map(|category| category.name.clone())
            .unwrap_or_default(),
        description: edited
            .map(|category| category.description.clone())
            .unwrap_or_default(),
        is_mirror: edited.is_some_and(|category| category.mode == "MIRROR"),
        channel_id: edited
            .and_then(|category| category.channel_id.clone())
            .unwrap_or_default(),
        channels: answer
            .forum_channels
            .iter()
            .map(|channel| ChannelChoice {
                id: channel.id.clone(),
                label: if channel.bot_can_manage {
                    format!("#{}", channel.name)
                } else {
                    format!("#{} ({no_permission})", channel.name)
                },
                is_closed: !channel.bot_can_manage,
            })
            .collect(),
        kept_role_ids: edited
            .map(|category| {
                category
                    .write_role_ids
                    .iter()
                    .filter(|id| !roles.iter().any(|role| role.id == **id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default(),
        roles: roles
            .into_iter()
            .map(|role| RoleChoice {
                is_picked: edited
                    .is_some_and(|category| category.write_role_ids.contains(&role.id)),
                id: role.id,
                name: role.name,
                color: if role.color == "#000000" {
                    String::new()
                } else {
                    role.color
                },
            })
            .collect(),
        staff_topics_only: edited.is_some_and(|category| category.staff_topics_only),
    }
}
