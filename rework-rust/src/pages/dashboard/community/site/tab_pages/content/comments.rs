//! The comments of the visitors.
use chrono_tz::Tz;
use runique::prelude::Serialize;

use crate::saved::Comment;
use pages_core::dashboard::shared::{
    page::{filter_links::FilterLink, page_links::query_of},
    writing::translated_texts::{date_and_time, text, text_with},
};

pub const COMMENT_STATUSES: [(&str, &str); 3] = [
    ("PENDING", "ste_comments_pending"),
    ("VISIBLE", "ste_comments_visible"),
    ("HIDDEN", "ste_comments_hidden"),
];

#[derive(Serialize)]
pub struct Comments {
    statuses: Vec<FilterLink>,
    rows: Vec<CommentRow>,
}

#[derive(Serialize)]
struct CommentRow {
    id: String,
    author: String,
    avatar_url: Option<String>,
    /// `Title of the page · 21/12/2026 18:30`.
    said: String,
    content: String,
    reason: String,
    can_show: bool,
    can_hide: bool,
}

/// The comments of `status`, as the bot listed them.
pub fn comments(listed: Vec<Comment>, status: &str, here: &str, zone: &Tz) -> Comments {
    Comments {
        statuses: COMMENT_STATUSES
            .iter()
            .map(|(each, label)| FilterLink {
                label: text(label),
                href: if *each == COMMENT_STATUSES[0].0 {
                    here.to_string()
                } else {
                    format!("{here}{}", query_of(&[("status", each)]))
                },
                active: *each == status,
            })
            .collect(),
        rows: listed
            .into_iter()
            .map(|comment| CommentRow {
                said: [
                    comment.page.map(|page| page.title),
                    comment.created_at.map(|date| date_and_time(&date, zone)),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · "),
                reason: comment
                    .moderation_reason
                    .as_deref()
                    .map(held_for)
                    .unwrap_or_default(),
                can_show: comment.status != "VISIBLE",
                can_hide: comment.status != "HIDDEN",
                id: comment.id,
                author: comment.author_name,
                avatar_url: comment.author_avatar,
                content: comment.content,
            })
            .collect(),
    }
}

/// Why the moderation held a comment back, from its code.
fn held_for(code: &str) -> String {
    if let Some(domain) = code.strip_prefix("scam_link:") {
        text_with("ste_reason_scam_link", &[("domain", domain)])
    } else if code == "scam_text" {
        text("ste_reason_scam_text")
    } else if let Some(score) = code.strip_prefix("toxicity:") {
        text_with("ste_reason_toxicity", &[("score", score)])
    } else {
        code.to_string()
    }
}
