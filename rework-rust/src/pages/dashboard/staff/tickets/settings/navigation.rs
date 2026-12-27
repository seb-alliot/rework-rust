//! The list of the sections, and the texts the script of the page reads.
use std::collections::BTreeMap;

use runique::prelude::{serde_json, *};

use super::fields::SPACES;
use tools::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub(super) struct Space {
    pub(super) key: &'static str,
    pub(super) label: String,
    pub(super) items: Vec<NavItem>,
    pub(super) is_current: bool,
}

#[derive(Serialize)]
pub(super) struct NavItem {
    pub(super) id: &'static str,
    pub(super) icon: &'static str,
    pub(super) label: String,
    pub(super) href: String,
    pub(super) active: bool,
}

pub(super) fn spaces_of(tab: &str, section: &str) -> Vec<Space> {
    SPACES
        .iter()
        .map(|&(key, label, items)| Space {
            key,
            label: text(label),
            is_current: items.iter().any(|(each, ..)| *each == section),
            items: items
                .iter()
                .map(|&(each, icon, label)| NavItem {
                    id: each,
                    icon,
                    label: text(label),
                    href: format!("{tab}?section={each}"),
                    active: each == section,
                })
                .collect(),
        })
        .collect()
}

/// What the script writes in the page, its `{…}` left for it to fill.
pub(super) fn script_texts() -> String {
    let left = |name: &str, keys: &[&str]| {
        let values: Vec<(&str, String)> = keys
            .iter()
            .map(|key| (*key, format!("{{{key}}}")))
            .collect();
        let values: Vec<(&str, &str)> = values
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect();
        text_with(name, &values)
    };
    let texts = BTreeMap::from([
        ("active", text("e1_tickets_active_badge")),
        ("activeOne", text("tq_active_one")),
        ("activeMany", left("tq_active_many", &["count"])),
        ("ready", text("tq_ready")),
        ("notReady", text("tq_not_ready_title")),
        ("progress", left("tkc2_progress", &["done", "total"])),
        ("typesDesc", left("e1_tickets_sec_types_desc", &["count"])),
        ("channel", text("e1_tickets_badge_channel")),
        ("dm", text("e1_tickets_badge_dm")),
        ("thread", text("e1_tickets_badge_thread")),
        ("globalMode", text("e1_tickets_badge_global_mode")),
        ("staffCount", left("tkc2_type_staff_count", &["count"])),
        ("inheritedStaff", text("e1_tickets_badge_inherited_staff")),
        (
            "formOne",
            left("e1_tickets_badge_form_with_questions_one", &["count"]),
        ),
        (
            "formMany",
            left("e1_tickets_badge_form_with_questions_other", &["count"]),
        ),
        ("direct", text("e1_tickets_badge_direct_creation")),
        ("modalTitle", text("tkc2_type_modal_title")),
        (
            "emptyQuestion",
            left("e1_tickets_err_empty_question", &["index", "type"]),
        ),
        ("inherit", left("e1_tickets_type_inherit", &["value"])),
        ("enabled", text("e1_tickets_type_enabled")),
        ("disabled", text("e1_tickets_type_disabled")),
        ("embedTitle", text("e1_tickets_default_embed_title")),
        ("embedDesc", text("e1_tickets_default_embed_desc")),
        (
            "welcomeTitle",
            left("e1_tickets_default_welcome_title", &["type_label"]),
        ),
        (
            "welcomeDesc",
            left(
                "e1_tickets_default_welcome_desc",
                &["user", "staff_mention", "description"],
            ),
        ),
        (
            "welcomeFooter",
            left("e1_tickets_default_welcome_footer", &["ticket_id"]),
        ),
        ("autoReply", text("tkai_auto_enable_desc")),
        ("autoNeedsKey", text("tkai_auto_needs_key")),
        ("webRestricted", text("tkc2_web_type_restricted")),
        ("always", text("tkbr_always")),
        ("whenAnswer", left("tkbr_when", &["question"])),
        ("pickAnswer", text("tkbr_pick")),
        ("reason", text("tk_preview_reason")),
        ("member", text("tkc2_preview_member")),
        ("noticeText", text("tn_default_text")),
        ("noticeTitle", text("tn_preview_title")),
        (
            "noticeCountdown",
            left("tn_preview_countdown", &["seconds"]),
        ),
    ]);
    serde_json::to_string(&texts).unwrap_or_default()
}
