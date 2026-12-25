//! What the search palette (Ctrl K) leads to, `CommandPalette.svelte`: the pages
//! of the server and their tabs, the console, the member's own pages, and what is
//! done from anywhere. Read once, when it first opens; the script searches it.
use runique::{axum::extract::Request, prelude::*};

use super::{
    page_frame::{self, Shell},
    page_tabs::tabs_of,
    page_words::words_of,
};
use crate::{rendered, visit::member_visit::Visit};
use base::{auth::signed_in::SignedIn, common::web::response::Failure};
use guild_core::user::access::is_bot_admin;
use tools::{
    page::page_links::{link_to, tab_link},
    writing::translated_texts::{Texts, text, text_with, texts},
};

const TEMPLATE: &str = "pages/command_palette.html";
const PROFILE: &str = "/profile";
const PREFERENCES: &str = "/userSettings";

/// Of the groups of the palette, and of the window to write to Kotbo's team.
const TEXTS: &[&str] = &[
    "common_close",
    "common_reason_fill_field",
    "cp_group_actions",
    "cp_group_pinned",
    "cp_group_recent",
    "cp_page",
    "d1_fb_cancel",
    "d1_fb_download_failed",
    "d1_fb_feedback_sent",
    "d1_fb_field_files",
    "d1_fb_field_message",
    "d1_fb_file_remove",
    "d1_fb_files_hint",
    "d1_fb_files_limit",
    "d1_fb_mine_empty",
    "d1_fb_mine_load_failed",
    "d1_fb_opt_bug",
    "d1_fb_opt_feedback",
    "d1_fb_opt_other",
    "d1_fb_opt_suggestion",
    "d1_fb_ph_message",
    "d1_fb_reply_failed",
    "d1_fb_reply_ph",
    "d1_fb_reply_send",
    "d1_fb_send_feedback_failed",
    "d1_fb_status_ACKNOWLEDGED",
    "d1_fb_status_DECLINED",
    "d1_fb_status_DONE",
    "d1_fb_status_NEW",
    "d1_fb_status_PLANNED",
    "d1_fb_submit",
    "d1_fb_subtitle_feedback",
    "d1_fb_tab_mine",
    "d1_fb_tab_send",
    "d1_fb_team",
    "d1_fb_title_feedback",
    "d1_fb_type_label",
    "d1_fb_warn_message",
    "d1_fb_write",
    "nav_group_general",
];

/// The pages of the console it names: address, text, icon. The text under it is
/// the same with `_sub`.
const CONSOLE: [(&str, &str, &str); 15] = [
    ("/admin", "cp_adm_overview", "activity"),
    ("/admin/servers", "cp_adm_servers", "server"),
    ("/admin/shards", "cp_adm_shards", "zap"),
    ("/admin/analytics", "cp_adm_analytics", "trending-up"),
    ("/admin/analytics/usage", "cp_adm_usage", "eye"),
    ("/admin/analytics/modules", "cp_adm_modules", "package"),
    ("/admin/broadcast", "cp_adm_broadcast", "megaphone"),
    ("/admin/security", "cp_adm_security", "shield-check"),
    ("/admin/content", "cp_adm_content", "filter"),
    ("/admin/activation", "cp_adm_activation", "key"),
    ("/admin/audit", "cp_adm_audit", "clipboard-list"),
    ("/admin/whitelabel", "cp_adm_whitelabel", "layers"),
    ("/admin/instances", "cp_adm_instances", "server"),
    ("/admin/gdpr", "cp_adm_gdpr", "shield-check"),
    ("/admin/config", "cp_adm_config", "settings"),
];

/// What `pages/command_palette.html` shows.
#[derive(Serialize)]
struct Palette {
    rows: Vec<Row>,
    /// The addresses of the pages pinned to the menu, in order.
    pinned: Vec<String>,
    text: Texts,
}

#[derive(Serialize)]
struct Row {
    label: String,
    about: String,
    icon: &'static str,
    group: String,
    /// Found by them, never shown.
    words: String,
    /// Of a page of the menu, as the browser remembers it.
    path: &'static str,
    /// Empty for what is done on the spot.
    href: String,
    /// `light` or `dark` for the theme, `feedback`, `logout`, or `missing`: what
    /// was searched for is asked of the team.
    does: &'static str,
}

impl Row {
    fn new(label: String, about: String, icon: &'static str, group: &str, href: String) -> Self {
        Self {
            label,
            about,
            icon,
            group: group.to_string(),
            words: String::new(),
            path: "",
            href,
            does: "",
        }
    }

    /// A tab of the page named `page`.
    fn tab(page: &str, name: &str, icon: &'static str, group: &str, href: String) -> Self {
        Self::new(
            format!("{page} › {}", text(name)),
            text_with("cp_tab_of", &[("page", page)]),
            icon,
            group,
            href,
        )
    }
}

impl Palette {
    /// `shell`: what surrounds the pages of the server, if there is one.
    fn of(user_id: &str, is_bot_admin: bool, shell: Option<&Shell>) -> Self {
        let mut rows = shell.map(pages).unwrap_or_default();
        if is_bot_admin {
            let group = text("cp_group_admin");
            rows.extend(CONSOLE.iter().map(|(href, name, icon)| {
                Row::new(
                    text(name),
                    text(&format!("{name}_sub")),
                    icon,
                    &group,
                    (*href).to_string(),
                )
            }));
        }
        rows.extend(own_pages(
            user_id,
            shell.map(|shell| shell.guild_id.as_str()),
        ));
        rows.extend(actions());
        Self {
            rows,
            pinned: shell
                .map(|shell| shell.favorites.clone())
                .unwrap_or_default(),
            text: texts(TEXTS),
        }
    }
}

/// The pages the member sees in the menu, each followed by its tabs.
fn pages(shell: &Shell) -> Vec<Row> {
    let mut rows = Vec::new();
    for (group, pages) in shell.menu.groups() {
        for page in pages {
            rows.push(Row {
                words: words_of(page.path),
                path: page.path,
                ..Row::new(
                    page.name.clone(),
                    text_with("cp_page_in", &[("group", &group)]),
                    page.icon,
                    &group,
                    page.href.clone(),
                )
            });
            rows.extend(tabs_of(page.path).iter().map(|tab| {
                let href = tab_link(&shell.guild_id, page.path, tab.id);
                Row {
                    words: words_of(&format!("{}/{}", page.path, tab.id)),
                    ..Row::tab(&page.name, tab.name, tab.icon, &group, href)
                }
            }));
        }
    }
    rows
}

/// The profile and the preferences. Without a server, the profile is the public
/// one, and the preferences have no address.
fn own_pages(user_id: &str, guild_id: Option<&str>) -> Vec<Row> {
    let group = text("cp_group_account");
    let name = text("cp_my_profile");
    let base = format!("{PROFILE}/{user_id}");
    let profile = match guild_id {
        Some(guild_id) => link_to(guild_id, &base),
        None => base.clone(),
    };
    let about = text("cp_user_profile");
    let mut rows = vec![Row::new(name.clone(), about, "user", &group, profile)];
    let Some(guild_id) = guild_id else {
        return rows;
    };
    rows.extend(tabs_of(PROFILE).iter().map(|tab| {
        let href = link_to(guild_id, &format!("{base}/{}", tab.id));
        Row::tab(&name, tab.name, tab.icon, &group, href)
    }));
    let name = text("cp_preferences");
    rows.extend(tabs_of(PREFERENCES).iter().map(|tab| {
        let href = tab_link(guild_id, PREFERENCES, tab.id);
        Row::tab(&name, tab.name, tab.icon, &group, href)
    }));
    rows
}

fn actions() -> [Row; 5] {
    let group = text("cp_group_actions");
    let account = text("cp_group_account");
    let action = |name: &str, about: String, icon: &'static str, does: &'static str| Row {
        does,
        ..Row::new(text(name), about, icon, &group, String::new())
    };
    [
        // The script keeps the theme that changes something.
        action("cp_theme_light", text("cp_appearance"), "sun", "light"),
        action("cp_theme_dark", text("cp_appearance"), "moon", "dark"),
        action("cp_feedback", text("cp_feedback_sub"), "bug", "feedback"),
        action("cp_logout", account, "log-out", "logout"),
        // Shown once nothing else is found.
        Row {
            group: text("cp_group_missing"),
            ..action("cp_suggest", text("cp_suggest_sub"), "lightbulb", "missing")
        },
    ]
}

/// `GET /dashboard/{guild_id}/palette`.
pub async fn of_server(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
) -> Result<Response, Failure> {
    let user_id = visit.member.session.user_id.clone();
    let framed = page_frame::load(&engine, &visit.member, "").await?;
    let is_bot_admin = is_bot_admin(&engine.db, &user_id).await?;
    let shell = framed.as_ref().map(|(shell, _)| shell);
    let palette = Palette::of(&user_id, is_bot_admin, shell);
    Ok(visit.show_part(TEMPLATE, "palette", &palette).await)
}

/// `GET /palette`: from the console, for who opens no server.
pub async fn without_server(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    request: Request,
) -> Result<Response, Failure> {
    let is_bot_admin = is_bot_admin(&engine.db, &session.user_id).await?;
    let palette = Palette::of(&session.user_id, is_bot_admin, None);
    Ok(rendered(request, TEMPLATE, "palette", &palette).await)
}
