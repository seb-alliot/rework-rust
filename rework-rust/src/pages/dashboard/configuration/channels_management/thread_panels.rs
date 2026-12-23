//! The messages whose buttons open a thread: one form for a panel, whose buttons
//! have a form of their own. The address says which one is edited (`?panel=`).
use runique::prelude::*;

use super::{
    Asked,
    auto_threads::{Addresses, NEW, Picker, archives, listed, picked},
    choice_cards::{Card, Described, cards},
};
use crate::{
    common::format::is_discord_id,
    guild::{access::Own, channels::thread_panels::overview},
    pages::dashboard::shared::{
        form_choices::{self, Choice, SelectOption, channel_name, keeping},
        member_visit::Visit,
        route_answers::read_answer,
        translated_texts::{number, text, text_with},
    },
};

/// The limits of the bot (`packages/shared/src/threadPanel`).
#[derive(Serialize)]
struct Limits {
    name: u32,
    title: u32,
    description: u32,
    buttons: u32,
    label: u32,
    emoji: u32,
    /// The questions of a form, one less when it offers tags.
    questions: u32,
    question: u32,
    example: u32,
    answer: u32,
    thread_name: u32,
    first_message: u32,
    roles: u32,
    tags: u32,
    offered_tags: u32,
    open: u32,
    /// In minutes.
    cooldown: u32,
    claim_days: u32,
}

const LIMITS: Limits = Limits {
    name: 80,
    title: 256,
    description: 2000,
    buttons: 10,
    label: 80,
    emoji: 64,
    questions: 4,
    question: 45,
    example: 100,
    answer: 4000,
    thread_name: 100,
    first_message: 2000,
    roles: 25,
    tags: 5,
    offered_tags: 25,
    open: 50,
    cooldown: 7 * 24 * 60,
    claim_days: 365,
};

const TARGETS: [Described; 3] = [
    ("public", "tp_target_public", &["tp_target_public_hint"]),
    ("private", "tp_target_private", &["tp_target_private_hint"]),
    ("forum", "tp_target_forum", &["tp_target_forum_hint"]),
];
const STYLES: [(&str, &str); 4] = [
    ("primary", "tp_style_primary"),
    ("secondary", "tp_style_secondary"),
    ("success", "tp_style_success"),
    ("danger", "tp_style_danger"),
];
/// In seconds, those Discord takes.
const SLOW_MODES: [i64; 14] = [
    0, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 21_600,
];
const NAME_MARKS: &str = "{title} {user} {username} {count} {date}";
const MESSAGE_MARKS: &str = "{user} {title} {answers} {count}";

/// `/auto-thread/panels`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    panels: Vec<Panel>,
    forums: Vec<Forum>,
}

#[derive(Deserialize)]
struct Forum {
    id: String,
    name: String,
    tags: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    id: String,
    name: String,
    emoji: Option<String>,
}

/// Read as the bot writes them; the template takes them by their Rust names.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct Panel {
    /// `None` until it is saved.
    id: Option<String>,
    channel_id: Option<String>,
    name: String,
    enabled: bool,
    title: String,
    description: String,
    color: String,
    image_url: Option<String>,
    log_channel_id: Option<String>,
    buttons: Vec<Button>,
    /// `None` until it is published.
    message_id: Option<String>,
    #[serde(default)]
    stats: Stats,
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct Stats {
    total: i64,
    open: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
struct Button {
    id: String,
    label: String,
    emoji: Option<String>,
    style: String,
    target: String,
    target_channel_id: Option<String>,
    title_label: String,
    title_placeholder: String,
    fields: Vec<Question>,
    name_template: String,
    starter_message: String,
    archive_minutes: i64,
    slowmode_seconds: i64,
    max_open_per_member: i64,
    cooldown_seconds: i64,
    allowed_role_ids: Vec<String>,
    mention_role_ids: Vec<String>,
    forum_tag_ids: Vec<String>,
    forum_choice_tag_ids: Vec<String>,
    resolved_tag_id: Option<String>,
    join_requests: bool,
    claim_after_days: i64,
}

/// `defaultThreadPanelButton`.
impl Default for Button {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: text("tp_default_button"),
            emoji: None,
            style: "primary".to_string(),
            target: "public".to_string(),
            target_channel_id: None,
            title_label: text("tp_default_title_label"),
            title_placeholder: String::new(),
            fields: Vec::new(),
            name_template: "{title}".to_string(),
            starter_message: String::new(),
            archive_minutes: 1440,
            slowmode_seconds: 0,
            max_open_per_member: 0,
            cooldown_seconds: 0,
            allowed_role_ids: Vec::new(),
            mention_role_ids: Vec::new(),
            forum_tag_ids: Vec::new(),
            forum_choice_tag_ids: Vec::new(),
            resolved_tag_id: None,
            join_requests: false,
            claim_after_days: 0,
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
struct Question {
    id: String,
    label: String,
    placeholder: String,
    style: String,
    required: bool,
    max_length: i64,
}

impl Default for Question {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            placeholder: String::new(),
            style: "paragraph".to_string(),
            required: false,
            max_length: 1000,
        }
    }
}

#[derive(Serialize)]
pub struct ThreadPanels {
    new: String,
    picker: Picker,
    /// `None` when the server has none yet.
    edited: Option<Edited>,
}

#[derive(Serialize)]
struct Edited {
    settings: Panel,
    status: String,
    /// Where it is once it is created or deleted.
    opens: String,
    leaves: String,
    delete_text: String,
    published: String,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    forums: Vec<Choice>,
    /// The tags of each forum, by its id.
    tags: Vec<ForumTags>,
    buttons: Vec<ButtonForm>,
    new_button: ButtonForm,
    new_question: Question,
    too_many_buttons: String,
    name_hint: String,
    message_hint: String,
    /// The number of the next thread.
    next: i64,
    limits: Limits,
}

#[derive(Serialize)]
struct ForumTags {
    id: String,
    tags: Vec<Choice>,
}

#[derive(Serialize)]
struct ButtonForm {
    /// Ends the ids and the names of its fields.
    key: String,
    settings: Button,
    styles: Vec<SelectOption>,
    targets: Vec<Card>,
    archives: Vec<SelectOption>,
    slow_modes: Vec<SelectOption>,
    cooldown_minutes: i64,
    tags: Vec<Choice>,
    has_forum: bool,
}

pub async fn load(visit: &Visit, here: &str, asked: &Asked) -> Option<ThreadPanels> {
    let (answer, channels, roles) = tokio::join!(
        read_answer::<Answer>(overview::read(visit.engine(), Own(visit.member.clone()))),
        form_choices::text_channels(visit),
        form_choices::roles(visit),
    );
    let Answer { panels, forums } = answer?;
    let saved: Vec<_> = panels
        .iter()
        .flat_map(|panel| [&panel.channel_id, &panel.log_channel_id])
        .collect();
    let channels = keeping(channels.unwrap_or_default(), &saved, "");
    let edited = if asked.panel.as_deref() == Some(NEW) {
        Some(Panel {
            id: None,
            channel_id: asked.channel.clone().filter(|id| is_discord_id(id)),
            name: text("tp_default_name"),
            enabled: true,
            title: text("tp_default_title"),
            description: text("tp_default_description"),
            color: "#5865f2".to_string(),
            image_url: None,
            log_channel_id: None,
            buttons: vec![Button::default()],
            message_id: None,
            stats: Stats::default(),
        })
    } else {
        panels
            .iter()
            .find(|panel| panel.id == asked.panel)
            .or(panels.first())
            .cloned()
    };
    let at = Addresses {
        here,
        name: "panel",
        other: ("config", asked.config.as_deref()),
    };
    let mut options: Vec<SelectOption> = panels
        .iter()
        .map(|panel| SelectOption {
            value: panel.id.clone().unwrap_or_default(),
            label: listed(&panel.channel_id, &panel.name, panel.enabled, &channels),
            picked: edited.as_ref().is_some_and(|edited| edited.id == panel.id),
        })
        .collect();
    if edited.as_ref().is_some_and(|edited| edited.id.is_none()) {
        options.push(SelectOption::of(NEW, "tp_new_panel", true));
    }
    Some(ThreadPanels {
        new: at.new_one(
            edited
                .as_ref()
                .and_then(|edited| edited.channel_id.as_deref()),
        ),
        picker: at.picker(options),
        edited: edited
            .map(|edited| Edited::of(edited, forums, channels, roles.unwrap_or_default(), &at)),
    })
}

impl Edited {
    fn of(
        settings: Panel,
        forums: Vec<Forum>,
        channels: Vec<Choice>,
        roles: Vec<Choice>,
        at: &Addresses,
    ) -> Self {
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
        let channels = keeping(channels, &targets(false), "");
        let forums = keeping(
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
            opens: at.of("{panel.id}"),
            leaves: at.first(),
            delete_text: format!(
                "{}\n\n{}",
                text("tp_delete_title"),
                text_with("tp_delete_desc", &[("name", &settings.name)])
            ),
            published: text_with("tp_published", &[("channel", &channel)]),
            roles: keeping(roles, &role_ids.iter().collect::<Vec<_>>(), ""),
            buttons: settings
                .buttons
                .iter()
                .enumerate()
                .map(|(index, button)| ButtonForm::of(index.to_string(), button.clone(), &tags))
                .collect(),
            new_button: ButtonForm::of("NEW".to_string(), Button::default(), &tags),
            new_question: Question::default(),
            too_many_buttons: text_with(
                "tp_err_buttons_too_many",
                &[("max", &LIMITS.buttons.to_string())],
            ),
            name_hint: text_with("tp_placeholders", &[("list", NAME_MARKS)]),
            message_hint: text_with("tp_placeholders", &[("list", MESSAGE_MARKS)]),
            next: settings.stats.total + 1,
            limits: LIMITS,
            channels,
            forums,
            tags,
            settings,
        }
    }
}

impl Tag {
    fn choice(&self) -> Choice {
        Choice {
            id: self.id.clone(),
            name: match &self.emoji {
                Some(emoji) => format!("{emoji} {}", self.name),
                None => self.name.clone(),
            },
        }
    }
}

impl ButtonForm {
    fn of(key: String, settings: Button, tags: &[ForumTags]) -> Self {
        let forum = tags
            .iter()
            .find(|forum| settings.target_channel_id.as_ref() == Some(&forum.id));
        let saved: Vec<_> = settings
            .forum_tag_ids
            .iter()
            .chain(&settings.forum_choice_tag_ids)
            .chain(&settings.resolved_tag_id)
            .cloned()
            .map(Some)
            .collect();
        Self {
            styles: picked(&STYLES, &settings.style),
            targets: cards(&TARGETS),
            archives: archives(settings.archive_minutes),
            slow_modes: SLOW_MODES
                .iter()
                .map(|seconds| SelectOption {
                    value: seconds.to_string(),
                    label: slow_mode(*seconds),
                    picked: *seconds == settings.slowmode_seconds,
                })
                .collect(),
            cooldown_minutes: (settings.cooldown_seconds as f64 / 60.0).round() as i64,
            has_forum: forum.is_some(),
            tags: keeping(
                forum.map(|forum| forum.tags.clone()).unwrap_or_default(),
                &saved.iter().collect::<Vec<_>>(),
                "",
            ),
            key,
            settings,
        }
    }
}

fn slow_mode(seconds: i64) -> String {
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
    if panel.id.is_none() {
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
