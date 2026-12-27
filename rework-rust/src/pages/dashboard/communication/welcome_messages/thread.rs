//! The thread opened for a newcomer: its settings, the messages sent in it one
//! after the other, and the menu that closes them.
use runique::prelude::*;

use super::{
    answer::{MenuPage, Step, Thread, USUAL_COLOR, USUAL_DELAY},
    role_menus::RoleMenus,
};
use dashboard_frame::visit::member_visit::Visit;
use tools::{
    forms::form_choices::{Choice, Select, SelectOption, with_missing_choices},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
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

/// What `thread_forms.js` says of the roles that replace one another.
const FORM_TEXTS: &[&str] = &[
    "announcements_role_enter_group_name",
    "announcements_role_exclusive_info",
    "announcements_role_exclusive_warning",
    "announcements_thread_nameless_page",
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
    preview_texts: &'static Texts,
    steps: Vec<StepRow>,
    most_steps: usize,
    role_menus: Vec<Choice>,
    pages: Vec<PageRow>,
    most_pages: usize,
    roles: Vec<Choice>,
    form_texts: &'static Texts,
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
pub struct StepRow {
    /// Its number, which its fields are named by.
    at: usize,
    content: String,
    name: String,
    avatar_url: String,
    delay: i64,
    /// The menu of roles under it, empty without one.
    role_menu_id: String,
    /// That menu was deleted since.
    has_lost_menu: bool,
}

/// A choice of the menu.
#[derive(Serialize)]
pub struct PageRow {
    /// Its number, which its fields are named by.
    at: usize,
    /// Empty for one that isn't saved yet.
    id: String,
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

/// Before the id of a channel, the address Discord opens it at.
pub fn channel_link(visit: &Visit) -> String {
    format!("https://discord.com/channels/{}/", visit.guild_id())
}

/// One more message.
pub fn new_step(at: usize) -> StepRow {
    step_row(at, Step::default(), &RoleMenus::default())
}

/// One more choice: it links to a channel, where a saved one without any links to
/// an address.
pub fn new_page(at: usize) -> PageRow {
    PageRow {
        link_mode: "channel",
        ..page_row(at, &MenuPage::default(), "")
    }
}

pub fn load(
    visit: &Visit,
    saved: Thread,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    role_menus: RoleMenus,
) -> ThreadTab {
    let channel_link = channel_link(visit);
    let pages: Vec<PageRow> = saved
        .pages
        .iter()
        .enumerate()
        .map(|(at, page)| page_row(at, page, &channel_link))
        .collect();
    // A channel or a role Discord no longer lists stays in its field.
    let linked: Vec<Option<String>> = pages
        .iter()
        .map(|page| Some(page.link_channel_id.clone()).filter(|id| !id.is_empty()))
        .collect();
    let given: Vec<&Option<String>> = saved.pages.iter().map(|page| &page.role_id).collect();
    let mut kept: Vec<&Option<String>> = linked.iter().collect();
    kept.push(&saved.channel_id);
    let channels = with_missing_choices(channels, &kept, "#");
    let roles = with_missing_choices(roles, &given, "@");
    let archive = saved.auto_archive_minutes.to_string();
    ThreadTab {
        is_on: saved.enabled,
        channel_id: saved.channel_id.unwrap_or_default(),
        channels,
        modes: [
            pick("public", "announcements_thread_mode_public"),
            pick("private", "announcements_thread_mode_private"),
        ],
        mode: saved.thread_mode,
        usual_name: text("bot_welcome_thread_name"),
        name_template: saved
            .thread_name_template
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
        sender: saved.webhook_name,
        sender_avatar: saved.webhook_avatar_url.unwrap_or_default(),
        has_menu: saved.menu_enabled,
        styles: [
            pick("buttons", "announcements_thread_menu_style_buttons"),
            pick("select", "announcements_thread_menu_style_select"),
        ],
        style: saved.menu_style,
        menu_placeholder: saved
            .menu_placeholder
            .unwrap_or_else(|| text("bot_welcome_menu_placeholder")),
        usual_title: text("bot_welcome_embed_title"),
        title: saved
            .embed_title
            .unwrap_or_else(|| text("bot_welcome_embed_title")),
        description: saved
            .embed_description
            .unwrap_or_else(|| text("bot_welcome_embed_desc")),
        color: saved.embed_color,
        usual_color: USUAL_COLOR,
        image_url: saved.embed_image_url.unwrap_or_default(),
        thumbnail_url: saved.embed_thumbnail_url.unwrap_or_default(),
        preview_texts: kept_texts(PREVIEW_TEXTS),
        steps: (0..)
            .zip(saved.steps)
            .map(|(at, step)| step_row(at, step, &role_menus))
            .collect(),
        role_menus: role_menus.offered,
        most_steps: MOST_STEPS,
        pages,
        most_pages: MOST_PAGES,
        roles,
        form_texts: kept_texts(FORM_TEXTS),
    }
}

fn step_row(at: usize, step: Step, role_menus: &RoleMenus) -> StepRow {
    let carried = role_menus.by_step.get(&step.id);
    let role_menu_id = carried.cloned().unwrap_or_default();
    let is_offered = role_menus
        .offered
        .iter()
        .any(|menu| menu.id == role_menu_id);
    StepRow {
        has_lost_menu: !role_menu_id.is_empty() && !is_offered,
        role_menu_id,
        at,
        content: step.content,
        name: step.name.unwrap_or_default(),
        avatar_url: step.avatar_url.unwrap_or_default(),
        delay: step.delay_ms.unwrap_or(USUAL_DELAY),
    }
}

/// A link to a channel of the server is shown as that channel.
fn page_row(at: usize, page: &MenuPage, channel_link: &str) -> PageRow {
    let link_url = page.link_url.clone().unwrap_or_default();
    let link_channel_id = link_url.strip_prefix(channel_link).unwrap_or_default();
    PageRow {
        at,
        id: page.id.clone(),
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
        link_mode: if link_channel_id.is_empty() {
            "url"
        } else {
            "channel"
        },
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
