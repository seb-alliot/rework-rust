//! The thread opened for a newcomer: its settings, the messages sent in it one
//! after the other, and the menu that closes them.
use runique::prelude::*;

use super::answer::{MenuPage, Step, Thread, USUAL_COLOR, USUAL_DELAY};
use crate::pages::dashboard::shared::{
    emojis::Emojis,
    form_choices::{Choice, Select, SelectOption, keeping},
    member_visit::Visit,
    translated_texts::{Texts, text, texts},
};

/// The bot's own limits.
const MOST_STEPS: usize = 20;
const MOST_PAGES: usize = 25;
/// The names of the texts of how long a thread stays open, by its minutes.
const ARCHIVES: [(&str, &str); 4] = [
    ("60", "announcements_thread_archive_1h"),
    ("1440", "announcements_thread_archive_24h"),
    ("4320", "announcements_thread_archive_3d"),
    ("10080", "announcements_thread_archive_7d"),
];

/// What `thread_menu_preview.js` writes where the form is empty.
const PREVIEW_TEXTS: &[&str] = &[
    "announcements_thread_embed_desc_fallback",
    "announcements_thread_embed_title_fallback",
    "announcements_thread_example",
    "announcements_thread_nameless_page",
    "announcements_thread_placeholder_default",
];

/// What `thread_forms.js` says of a sequence or a menu it refuses, and of the
/// roles that replace one another.
const FORM_TEXTS: &[&str] = &[
    "announcements_role_enter_group_name",
    "announcements_role_exclusive_info",
    "announcements_role_exclusive_warning",
    "announcements_thread_nameless_page",
    "announcements_thread_page_embed_missing_fields_error",
    "announcements_thread_page_exclusive_min_roles_error",
    "announcements_thread_page_exclusive_missing_group_error",
    "announcements_thread_page_link_missing_error",
    "announcements_thread_page_missing_label_error",
    "announcements_thread_page_role_missing_error",
    "announcements_thread_sequence_empty_content_error",
];

/// What `components/welcome/thread.html` shows.
#[derive(Serialize)]
pub struct ThreadTab {
    is_on: bool,
    channel_id: String,
    channels: Vec<Choice>,
    mode: String,
    modes: [Pick; 2],
    name_template: String,
    usual_name: String,
    archive: Select,
    shows_typing: bool,
    deletes_idle: bool,
    idle_hours: i64,
    sender: String,
    sender_avatar: String,
    has_menu: bool,
    style: String,
    styles: [Pick; 2],
    menu_placeholder: String,
    title: String,
    usual_title: String,
    description: String,
    color: String,
    usual_color: &'static str,
    image_url: String,
    thumbnail_url: String,
    preview_texts: Texts,
    /// Before the id of a channel, the address Discord opens it at.
    channel_link: String,
    steps: Vec<StepRow>,
    blank_step: StepRow,
    most_steps: usize,
    pages: Vec<PageRow>,
    blank_page: PageRow,
    most_pages: usize,
    roles: Vec<Choice>,
    form_texts: Texts,
    emojis: Emojis,
}

/// A choice of `components/actions/segmented.html`.
#[derive(Serialize)]
struct Pick {
    value: &'static str,
    label: String,
}

fn pick(value: &'static str, label: &str) -> Pick {
    Pick {
        value,
        label: text(label),
    }
}

#[derive(Serialize)]
struct StepRow {
    content: String,
    name: String,
    avatar_url: String,
    delay: i64,
}

/// A choice of the menu; `key` tells its radios from those of the others.
#[derive(Serialize)]
struct PageRow {
    key: String,
    label: String,
    emoji: String,
    summary: String,
    /// `EMBED`, `ROLE` or `LINK`.
    kind: &'static str,
    role_id: String,
    role_action: &'static str,
    role_group: String,
    /// `channel` or `url`.
    link_mode: &'static str,
    link_channel_id: String,
    link_url: String,
    embed_title: String,
    embed_description: String,
    embed_color: String,
    embed_image_url: String,
    embed_thumbnail_url: String,
}

pub fn load(visit: &Visit, saved: Thread, channels: Vec<Choice>, roles: Vec<Choice>) -> ThreadTab {
    let channel_link = format!("https://discord.com/channels/{}/", visit.guild_id());
    let pages: Vec<PageRow> = saved
        .pages
        .iter()
        .enumerate()
        .map(|(at, page)| page_row(at.to_string(), page, &channel_link))
        .collect();
    // A channel or a role Discord no longer lists stays in its field.
    let linked: Vec<Option<String>> = pages
        .iter()
        .map(|page| Some(page.link_channel_id.clone()).filter(|id| !id.is_empty()))
        .collect();
    let given: Vec<&Option<String>> = saved.pages.iter().map(|page| &page.role_id).collect();
    let mut kept: Vec<&Option<String>> = linked.iter().collect();
    kept.push(&saved.channel_id);
    let archive = saved.auto_archive_minutes.to_string();
    ThreadTab {
        is_on: saved.enabled,
        channel_id: saved.channel_id.clone().unwrap_or_default(),
        channels: keeping(channels, &kept, "#"),
        modes: [
            pick("public", "announcements_thread_mode_public"),
            pick("private", "announcements_thread_mode_private"),
        ],
        mode: saved.thread_mode.clone(),
        usual_name: text("bot_welcome_thread_name"),
        name_template: saved
            .thread_name_template
            .clone()
            .unwrap_or_else(|| text("bot_welcome_thread_name")),
        archive: Select {
            name: "autoArchiveMinutes",
            label: text("announcements_thread_auto_archive_label"),
            options: ARCHIVES
                .into_iter()
                .map(|(minutes, label)| SelectOption::of(minutes, label, minutes == archive))
                .collect(),
        },
        shows_typing: saved.typing_enabled,
        deletes_idle: saved.inactivity_delete_enabled,
        idle_hours: saved.inactivity_delete_hours,
        sender: saved.webhook_name.clone(),
        sender_avatar: saved.webhook_avatar_url.clone().unwrap_or_default(),
        has_menu: saved.menu_enabled,
        styles: [
            pick("buttons", "announcements_thread_menu_style_buttons"),
            pick("select", "announcements_thread_menu_style_select"),
        ],
        style: saved.menu_style.clone(),
        menu_placeholder: saved
            .menu_placeholder
            .clone()
            .unwrap_or_else(|| text("bot_welcome_menu_placeholder")),
        usual_title: text("bot_welcome_embed_title"),
        title: saved
            .embed_title
            .clone()
            .unwrap_or_else(|| text("bot_welcome_embed_title")),
        description: saved
            .embed_description
            .clone()
            .unwrap_or_else(|| text("bot_welcome_embed_desc")),
        color: saved.embed_color.clone(),
        usual_color: USUAL_COLOR,
        image_url: saved.embed_image_url.clone().unwrap_or_default(),
        thumbnail_url: saved.embed_thumbnail_url.clone().unwrap_or_default(),
        preview_texts: texts(PREVIEW_TEXTS),
        steps: saved.steps.iter().map(step_row).collect(),
        blank_step: step_row(&Step::default()),
        most_steps: MOST_STEPS,
        blank_page: page_row("NEW".into(), &MenuPage::default(), &channel_link),
        pages,
        most_pages: MOST_PAGES,
        roles: keeping(roles, &given, "@"),
        form_texts: texts(FORM_TEXTS),
        emojis: Emojis::of(visit.guild_id()),
        channel_link,
    }
}

fn step_row(step: &Step) -> StepRow {
    StepRow {
        content: step.content.clone(),
        name: step.name.clone().unwrap_or_default(),
        avatar_url: step.avatar_url.clone().unwrap_or_default(),
        delay: step.delay_ms.unwrap_or(USUAL_DELAY),
    }
}

/// A link to a channel of the server is shown as that channel.
fn page_row(key: String, page: &MenuPage, channel_link: &str) -> PageRow {
    let link_url = page.link_url.clone().unwrap_or_default();
    let link_channel_id = link_url.strip_prefix(channel_link).unwrap_or_default();
    // A new page links to a channel; a saved one without any, to an address.
    let links_channel = !link_channel_id.is_empty() || key == "NEW";
    PageRow {
        key,
        label: page.label.clone(),
        emoji: page.emoji.clone().unwrap_or_default(),
        summary: page.summary.clone().unwrap_or_default(),
        kind: match page.action_type.as_deref() {
            Some("ROLE") => "ROLE",
            Some("LINK") => "LINK",
            _ => "EMBED",
        },
        role_id: page.role_id.clone().unwrap_or_default(),
        role_action: match page.role_action.as_deref() {
            Some("REMOVE") => "REMOVE",
            Some("TOGGLE") => "TOGGLE",
            Some("EXCLUSIVE") => "EXCLUSIVE",
            _ => "ADD",
        },
        role_group: page.role_group.clone().unwrap_or_default(),
        link_mode: if links_channel { "channel" } else { "url" },
        link_channel_id: link_channel_id.to_string(),
        link_url,
        embed_title: page.embed_title.clone().unwrap_or_default(),
        embed_description: page.embed_description.clone().unwrap_or_default(),
        embed_color: page
            .embed_color
            .clone()
            .unwrap_or_else(|| USUAL_COLOR.to_string()),
        embed_image_url: page.embed_image_url.clone().unwrap_or_default(),
        embed_thumbnail_url: page.embed_thumbnail_url.clone().unwrap_or_default(),
    }
}
