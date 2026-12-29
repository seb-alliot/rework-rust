//! What the menu of an invitation offers.
use runique::prelude::*;

use super::invites_tab::Where;
use crate::saved::Invite;
use tools::writing::translated_texts::{text, text_with};

/// The form its buttons send, each to its address.
const CHANGES: &str = "invitations-changes";

/// An entry of `components/actions/menu.html`.
#[derive(Serialize, Default)]
pub(super) struct MenuItem {
    label: String,
    icon: &'static str,
    href: Option<String>,
    step: Option<String>,
    sends: Option<String>,
    form: &'static str,
    confirms: Option<String>,
    confirm_label: Option<String>,
    tone: &'static str,
    danger: bool,
}

pub(super) fn menu(invite: &Invite, details: String, names: String, at: &Where) -> Vec<MenuItem> {
    let code = &invite.code;
    let sends = |change: &str| {
        let link = format!(
            "{}/links/{}",
            at.address,
            runique::urlencoding::encode(code)
        );
        Some(format!("{link}/{change}{}", at.query))
    };
    let mut items = vec![
        MenuItem {
            label: text("iv_details"),
            icon: "trending-up",
            href: Some(details),
            ..MenuItem::default()
        },
        MenuItem {
            label: text("iv_copy_link"),
            icon: "copy",
            step: Some(format!("copy:{code}")),
            ..MenuItem::default()
        },
    ];
    if !at.may_moderate {
        return items;
    }
    items.push(MenuItem {
        label: text(
            if invite
                .source_label
                .as_deref()
                .is_some_and(|name| !name.is_empty())
            {
                "iv_rename_source"
            } else {
                "iv_name_source"
            },
        ),
        icon: "tag",
        href: Some(names),
        ..MenuItem::default()
    });
    items.push(MenuItem {
        label: text(if invite.is_suspended {
            "iv_restore"
        } else {
            "iv_status_suspended"
        }),
        icon: if invite.is_suspended { "play" } else { "pause" },
        sends: sends(if invite.is_suspended {
            "restore"
        } else {
            "suspend"
        }),
        form: CHANGES,
        ..MenuItem::default()
    });
    items.push(MenuItem {
        label: text("iv_purge"),
        icon: "trash-2",
        sends: sends("purge"),
        form: CHANGES,
        confirms: Some(text_with("iv_purge_confirm", &[("code", code)])),
        confirm_label: Some(text("iv_purge")),
        tone: "danger",
        danger: true,
        ..MenuItem::default()
    });
    items.push(MenuItem {
        label: text("iv_delete"),
        icon: "x",
        sends: sends("delete"),
        form: CHANGES,
        confirms: Some(format!(
            "{}\n\n{}",
            text_with("iv_delete_confirm", &[("code", code)]),
            text("iv_delete_confirm_desc")
        )),
        danger: true,
        ..MenuItem::default()
    });
    items
}
