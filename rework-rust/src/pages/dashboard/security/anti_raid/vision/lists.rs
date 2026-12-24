//! The lists of images of the server.
use runique::prelude::*;

use super::bot_answers::{Image, List};
use crate::settings::{VISION_SANCTIONS, durations};
use page_settings_cards::{Pick, label_of};
use pages_core::dashboard::shared::{
    forms::form_choices::{Choice, channel_name},
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct ListRow {
    pub(super) id: String,
    pub(super) name: String,
    href: String,
    details: String,
    enabled: bool,
    is_open: bool,
    delete_confirm: String,
    channels: Vec<Pick>,
    sanctions: Vec<Pick>,
    durations: Vec<Pick>,
    shows_duration: bool,
}

#[derive(Serialize)]
pub(super) struct Opened {
    /// As in the address: `server` for the server's catalog.
    pub(super) id: String,
    /// `null` for the server's catalog, as the bot takes it.
    pub(super) list_id: String,
    pub(super) title: String,
    pub(super) drop_hint: String,
    pub(super) images: Vec<ImageCard>,
}

#[derive(Serialize)]
pub(super) struct ImageCard {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) thumb: String,
    origin: String,
    is_allowed: bool,
    /// The status its button gives it.
    flip: &'static str,
    flip_label: String,
}

impl ListRow {
    pub(super) fn of(list: &List, page: &str, opened: Option<&str>, channels: &[Choice]) -> Self {
        let review = list.review_channel_id.as_deref().unwrap_or_default();
        let sanction = list.sanction.as_deref().unwrap_or_default();
        let none = |label: &str, picked: bool| Pick {
            value: String::new(),
            label: text(label),
            picked,
            when: None,
        };
        let mut channel_picks = vec![none("common_none", review.is_empty())];
        channel_picks.extend(channels.iter().map(|channel| Pick {
            value: channel.id.clone(),
            label: channel.name.clone(),
            picked: channel.id == review,
            when: None,
        }));
        let mut sanctions = vec![none("vis_default_sanction", sanction.is_empty())];
        sanctions.extend(VISION_SANCTIONS.iter().map(|(value, label)| Pick {
            value: sea_orm::Iden::to_string(value),
            label: label_of(label),
            picked: *value == sanction,
            when: None,
        }));
        let saved = list
            .duration_min
            .map(|minutes| minutes.to_string())
            .unwrap_or_default();
        let mut durations = durations(&saved, "sanction");
        for option in &mut durations {
            if let Some(when) = option.when.as_mut() {
                when.follow(sanction);
            }
        }
        Self {
            href: format!("{page}?list={}", list.id),
            details: format!(
                "{} · {}",
                text_with(
                    "vis_image_count",
                    &[("count", &list.image_count.to_string())]
                ),
                if review.is_empty() {
                    text("vis_review_none")
                } else {
                    text_with(
                        "vis_review_in",
                        &[("channel", &channel_name(review, channels))],
                    )
                }
            ),
            enabled: list.enabled,
            is_open: opened == Some(list.id.as_str()),
            delete_confirm: format!(
                "{}\n\n{}",
                text_with("vis_delete_list_title", &[("name", &list.name)]),
                text_with(
                    "vis_delete_list_desc",
                    &[("count", &list.image_count.to_string())]
                )
            ),
            channels: channel_picks,
            sanctions,
            durations,
            shows_duration: matches!(sanction, "TIMEOUT" | "BAN" | "JAIL"),
            id: list.id.clone(),
            name: list.name.clone(),
        }
    }
}

impl ImageCard {
    pub(super) fn of(image: Image) -> Self {
        let is_allowed = image.status == "ALLOWED";
        let origin = if image.parent_id.is_some() {
            text("vis_src_variant")
        } else {
            match image.source.as_str() {
                "HONEYPOT" => "Honeypot".to_string(),
                "REVIEW" => text("vis_src_confirmed"),
                "DISMISSED" => text("vis_src_dismissed"),
                _ => text("vis_src_added"),
            }
        };
        Self {
            origin: format!(
                "{origin} · {}",
                text_with("vis_hits", &[("count", &image.hits.to_string())])
            ),
            name: image.filename.unwrap_or_else(|| text("vis_unnamed")),
            thumb: image.thumb.unwrap_or_default(),
            flip: if is_allowed { "BLOCKED" } else { "ALLOWED" },
            flip_label: text(if is_allowed { "vis_ban" } else { "vis_allow" }),
            is_allowed,
            id: image.id,
        }
    }
}
