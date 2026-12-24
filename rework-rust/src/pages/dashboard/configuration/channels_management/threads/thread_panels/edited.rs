//! The form of a panel.
use runique::prelude::*;

use super::{
    panel_buttons::{ButtonForm, buttons_list},
    saved::{Forum, Panel, Tag},
};
use crate::{choice_cards::Described, rows::RowState, threads::auto_threads::Addresses};
use formulaires::channels_management::{BUTTON_LIMITS, ButtonLimits};
use pages_core::dashboard::shared::{
    forms::form_choices::{Choice, channel_name, with_missing_choices},
    writing::translated_texts::{number, text, text_with},
};

/// The limits of the bot (`packages/shared/src/threadPanel`).
#[derive(Serialize)]
pub(super) struct Limits {
    pub(super) name: u32,
    title: u32,
    description: u32,
    pub(super) buttons: u32,
}

const LIMITS: Limits = Limits {
    name: 80,
    title: 256,
    description: 2000,
    buttons: 10,
};

pub(super) const TARGETS: [Described; 3] = [
    ("public", "tp_target_public", &["tp_target_public_hint"]),
    ("private", "tp_target_private", &["tp_target_private_hint"]),
    ("forum", "tp_target_forum", &["tp_target_forum_hint"]),
];

const NAME_MARKS: &str = "{title} {user} {username} {count} {date}";

const MESSAGE_MARKS: &str = "{user} {title} {answers} {count}";

/// The panel that is edited, with what its buttons pick from.
#[derive(Serialize)]
pub struct Edited {
    pub(super) settings: Panel,
    pub(super) status: String,
    /// Where all of them are changed, and what follows: the one shown.
    pub(super) list: String,
    pub(super) shown: String,
    pub(super) delete_text: String,
    pub(super) channels: Vec<Choice>,
    pub(super) roles: Vec<Choice>,
    pub(super) forums: Vec<Choice>,
    /// The tags of each forum, by its id.
    pub(super) tags: Vec<ForumTags>,
    /// The new ones of a saved panel, which aren't in it yet, are in their place.
    pub(super) buttons: Vec<ButtonForm>,
    /// Whether they aren't those it was last saved with.
    pub(super) has_changed_rows: bool,
    /// Where one more comes from, and where they are changed.
    pub(super) buttons_at: String,
    pub(super) too_many_buttons: String,
    /// Whether too many new ones already are drafts.
    pub(super) has_all_drafts: bool,
    pub(super) name_hint: String,
    pub(super) message_hint: String,
    /// The number of the next thread.
    pub(super) next: i64,
    pub(super) limits: Limits,
    pub(super) button_limits: ButtonLimits,
}

#[derive(Serialize)]
pub(super) struct ForumTags {
    pub(super) id: String,
    pub(super) tags: Vec<Choice>,
}

impl Edited {
    pub(super) fn of(
        settings: Panel,
        forums: Vec<Forum>,
        channels: Vec<Choice>,
        roles: Vec<Choice>,
        at: &Addresses,
    ) -> Self {
        let buttons_at = buttons_list(at.here, settings.id.as_deref().unwrap_or_default());
        let tags: Vec<ForumTags> = forums
            .iter()
            .map(|forum| ForumTags {
                id: forum.id.clone(),
                tags: forum.tags.iter().map(Tag::choice).collect(),
            })
            .collect();
        let targets = |is_forum: bool| -> Vec<&Option<String>> {
            let buttons = settings.buttons.iter();
            buttons
                .filter(|button| (button.target == "forum") == is_forum)
                .map(|button| &button.target_channel_id)
                .collect()
        };
        let channels = with_missing_choices(channels, &targets(false), "");
        let forums = with_missing_choices(
            forums
                .into_iter()
                .map(|forum| Choice {
                    id: forum.id,
                    name: format!("💬 {}", forum.name),
                })
                .collect(),
            &targets(true),
            "",
        );
        let role_ids: Vec<_> = settings
            .buttons
            .iter()
            .flat_map(|button| {
                button
                    .allowed_role_ids
                    .iter()
                    .chain(&button.mention_role_ids)
            })
            .cloned()
            .map(Some)
            .collect();
        let channel = settings
            .channel_id
            .as_deref()
            .map(|id| channel_name(id, &channels))
            .unwrap_or_default();
        Self {
            status: status(&settings, &channel),
            list: format!("{}/panels", at.here),
            shown: at.shown(settings.id.as_deref()),
            delete_text: format!(
                "{}\n\n{}",
                text("tp_delete_title"),
                text_with("tp_delete_desc", &[("name", &settings.name)])
            ),
            roles: with_missing_choices(roles, &role_ids.iter().collect::<Vec<_>>(), ""),
            buttons: settings
                .buttons
                .iter()
                .map(|button| {
                    let state = RowState::of(&buttons_at, &button.id);
                    ButtonForm::of(state, button.clone(), &tags)
                })
                .collect(),
            has_changed_rows: false,
            buttons_at,
            too_many_buttons: text_with(
                "tp_err_buttons_too_many",
                &[("max", &LIMITS.buttons.to_string())],
            ),
            has_all_drafts: false,
            name_hint: text_with("tp_placeholders", &[("list", NAME_MARKS)]),
            message_hint: text_with("tp_placeholders", &[("list", MESSAGE_MARKS)]),
            next: settings.stats.total + 1,
            limits: LIMITS,
            button_limits: BUTTON_LIMITS,
            channels,
            forums,
            tags,
            settings,
        }
    }
}

pub(super) fn slow_mode(seconds: i64) -> String {
    let (name, count) = match seconds {
        0 => return text("tp_slowmode_off"),
        3600.. => ("tp_hours", seconds / 3600),
        60.. => ("tp_minutes", seconds / 60),
        _ => ("at_seconds", seconds),
    };
    text_with(name, &[("count", &count.to_string())])
}

fn status(panel: &Panel, channel: &str) -> String {
    let place = if panel.message_id.is_some() {
        text_with("tp_status_published", &[("channel", channel)])
    } else {
        text("tp_status_unpublished")
    };
    if panel.is_draft {
        return place;
    }
    let threads = text_with(
        "tp_stats",
        &[
            ("open", &number(panel.stats.open)),
            ("total", &number(panel.stats.total)),
        ],
    );
    format!("{place} · {threads}")
}
