//! The choices `PUT /welcome-thread/pages` sends: those of the menu that closes the
//! thread, in their order.
use runique::{
    prelude::{serde_json::Value, *},
    translation::tf,
};

use super::bad_request;
use base_web::response::Failure;
use base_writing::sent_values::{cut_text, text};
use entities_servers::welcome_menu_page::ActiveModel;
use forms_welcome_messages::{GroupProblem, Groups, SentPage};

/// As many as Discord takes in a menu.
const MOST: usize = 25;
const LONGEST_LABEL: usize = 80;
const LONGEST_SUMMARY: usize = 100;
const LONGEST_TITLE: usize = 256;
const LONGEST_DESCRIPTION: usize = 4096;
const USUAL_COLOR: &str = "#5865F2";

/// The choices of the server `guild_id`, or why they can't be saved.
pub fn rows(sent: &Value, guild_id: &str) -> Result<Vec<SentPage>, Failure> {
    let Some(sent) = sent["pages"].as_array() else {
        return Err(bad_request("api.welcome_thread_pages_expected"));
    };
    if sent.len() > MOST {
        return Err(bad_request("api.welcome_thread_pages_limit"));
    }
    let mut groups = Groups::default();
    let mut pages = Vec::new();
    for (order, sent) in (0..).zip(sent) {
        let mut page = page(sent, &mut groups)?;
        page.row.guild_id = Set(guild_id.to_string());
        page.row.order = Set(order);
        pages.push(page);
    }
    if let Some(group) = groups.with_one_role() {
        let why = tf("api.welcome_thread_group_too_small", &[&group]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    Ok(pages)
}

fn page(sent: &Value, groups: &mut Groups) -> Result<SentPage, Failure> {
    let part = |name: &str| text(sent.get(name));
    let or_none = |name: &str| Some(part(name)).filter(|text| !text.is_empty());
    let kept = |name: &str, longest: usize| {
        Set(or_none(name).map(|text| cut_text(text, longest).to_string()))
    };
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
    let link = or_none("linkUrl").filter(|_| kind == "LINK");

    if part("label").is_empty() {
        return Err(bad_request("api.welcome_thread_page_unlabelled"));
    }
    if kind == "EMBED" && (part("embedTitle").is_empty() || part("embedDescription").is_empty()) {
        return Err(bad_request("api.welcome_thread_embed_incomplete"));
    }
    if kind == "ROLE" && role.is_none() {
        return Err(bad_request("api.welcome_thread_role_missing"));
    }
    if kind == "LINK" && link.is_none() {
        return Err(bad_request("api.welcome_thread_link_missing"));
    }
    let group = match role {
        Some(role) if role_action == "EXCLUSIVE" => {
            let group = groups.add(part("roleGroup"), role);
            Some(group.map_err(|problem| {
                bad_request(match problem {
                    GroupProblem::Unnamed => "api.welcome_thread_group_missing",
                    GroupProblem::TooLong => "api.welcome_thread_group_too_long",
                    GroupProblem::RoleInTwo => "api.welcome_thread_role_in_two_groups",
                })
            })?)
        }
        _ => None,
    };
    Ok(SentPage {
        id: or_none("id").map(str::to_string),
        row: ActiveModel {
            label: Set(cut_text(part("label"), LONGEST_LABEL).to_string()),
            emoji: address("emoji"),
            summary: kept("summary", LONGEST_SUMMARY),
            action_type: Set(kind.to_string()),
            role_id: Set(role.map(str::to_string)),
            role_action: Set(role_action.to_string()),
            role_group: Set(group),
            link_url: Set(link.map(str::to_string)),
            embed_title: kept("embedTitle", LONGEST_TITLE),
            embed_description: kept("embedDescription", LONGEST_DESCRIPTION),
            embed_color: Set(or_none("embedColor").unwrap_or(USUAL_COLOR).to_string()),
            embed_image_url: address("embedImageUrl"),
            embed_thumbnail_url: address("embedThumbnailUrl"),
            ..Default::default()
        },
    })
}
