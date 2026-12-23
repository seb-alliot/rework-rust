//! What is around every page of the dashboard: the menu, the servers, the
//! member's account.
use chrono::TimeDelta;
use runique::prelude::serde_json;
use runique::prelude::*;

use crate::pages::dashboard::{
    layout::side_menu::{Menu, Reader},
    shared::{
        page_links::{home_of, link_to},
        translated_texts::{Texts, counted, text, text_with, texts},
    },
};
use crate::{
    common::response::Failure,
    guild::{
        access::{Access, InGuild},
        setup, state,
    },
    notifications,
    user::{
        access,
        views::{OpenGuild, Reachable},
    },
};

const DISCORD_IMAGES: &str = "https://cdn.discordapp.com";

/// The most unread notifications the bell counts.
const MOST_COUNTED: i64 = 99;

const TEXTS: &[&str] = &[
    "a11y_command_palette",
    "a11y_main_nav",
    "announcements_role_action_remove",
    "channel_links_link_copied",
    "common_clear",
    "common_close",
    "common_copy",
    "common_delete",
    "confirm_impacts_title",
    "cp_hint_navigate",
    "cp_hint_open",
    "cp_no_result",
    "cp_search_ph",
    "d7_cancel",
    "d7_confirm",
    "d7_confirm_required",
    "d7_type_to_confirm_post",
    "d7_type_to_confirm_pre",
    "e6_multi_select_all_selected",
    "e6_searchable_select_create",
    "e6_searchable_select_no_results",
    "wr_banner_desc",
    "wr_banner_dismiss",
    "wr_banner_open",
    "wr_banner_title",
    "wr_nav",
    "me_title",
    "mlx_skip",
    "mp_module_off_title",
    "nav_account",
    "nav_language",
    "nav_pinned",
    "nav_plan_freemium",
    "nav_plan_plus",
    "nav_switch_server",
    "nav_theme",
    "nav_theme_dark_short",
    "nav_theme_light_short",
    "navbar_documentation",
    "navbar_feedback",
    "navbar_logout",
    "navbar_my_profile",
    "navbar_settings",
    "nbx_open_nav",
    "sbx_close",
    "sbx_search",
    "save_failed",
];

/// What the pages read of the server's state (`guild::state`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub guild_name: String,
    pub plan: String,
    trial_ends_at: Option<DateTime<Utc>>,
    pub module_states: HashMap<String, bool>,
    pub feature_access: HashMap<String, Rights>,
    pub modules: Vec<ModuleState>,
    pub sidebar_favorites: Vec<String>,
    pub is_staff_server: bool,
    /// Where the bot writes its logs, empty for nowhere.
    /// The last changes, those the member may read.
    #[serde(default)]
    pub audit_trail: Vec<AuditEntry>,
    pub log_channel_id: String,
    pub log_ignored_channel_ids: Vec<String>,
    /// Whose members open the dashboard, empty for none.
    pub moderator_role_id: String,
    #[serde(flatten)]
    pub rules: RulesSettings,
    member: Option<Member>,
}

/// A change of the server, from the dashboard or from Discord.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntry {
    pub user: String,
    pub action: String,
    pub module: String,
    /// `discord` or `dashboard`.
    pub source: String,
    pub date_iso: Option<DateTime<Utc>>,
}

/// Where the rules are published, and what accepting them does; an empty id is
/// none.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesSettings {
    pub config_channel_id: String,
    pub regulation_channel_id: String,
    pub regulation_role_id: Option<String>,
    pub regulation_verification_enabled: bool,
    pub regulation_lock_enabled: bool,
}

impl Overview {
    /// Whether the server turned the module off: the bot then closes its API.
    pub fn is_off(&self, module: &str) -> bool {
        self.module_states.get(module) == Some(&false)
    }

    pub fn may_view(&self, section: &str) -> bool {
        self.rights(section).is_some_and(|rights| rights.can_view)
    }

    pub fn may_configure(&self, section: &str) -> bool {
        self.rights(section)
            .is_some_and(|rights| rights.can_configure)
    }

    pub fn may_moderate(&self, section: &str) -> bool {
        self.rights(section)
            .is_some_and(|rights| rights.can_moderate)
    }

    pub fn may_delete(&self, section: &str) -> bool {
        self.rights(section).is_some_and(|rights| rights.can_delete)
    }

    /// Whether the member settles what the others wrote in `section`: whoever
    /// moderates does, unless the section takes it from them.
    pub fn may_settle(&self, section: &str, access: Access) -> bool {
        access.can_manage_settings()
            || self
                .rights(section)
                .map_or(access.can_moderate(), |rights| rights.can_moderate)
    }

    /// A module the server doesn't list is on.
    pub fn is_on(&self, module: &str) -> bool {
        let listed = self.modules.iter().find(|each| each.id == module);
        listed.is_none_or(ModuleState::is_on)
    }

    fn rights(&self, section: &str) -> Option<&Rights> {
        self.feature_access.get(section)
    }
}

/// A module, as `guild::state::catalog` lists it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleState {
    pub id: String,
    status: String,
    pub category: String,
    pub icon: String,
    /// Can't be turned off.
    pub is_fixed: bool,
    pub requires: Vec<String>,
    pub dependents: Vec<String>,
    /// The modules it waits for.
    pub blocked_by: Vec<String>,
    pub locked_by_plan: bool,
    pub required_plan: Option<String>,
    pub settings_path: Option<String>,
}

impl ModuleState {
    pub fn is_on(&self) -> bool {
        self.status == "active"
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rights {
    pub can_view: bool,
    #[serde(default)]
    pub can_configure: bool,
    #[serde(default)]
    pub can_moderate: bool,
    #[serde(default)]
    pub can_delete: bool,
}

#[derive(Deserialize)]
struct Member {
    roles: Vec<Role>,
}

#[derive(Deserialize)]
struct Role {
    name: String,
    position: i64,
    managed: bool,
}

/// What `layouts/dashboard.html` shows.
#[derive(Serialize)]
pub struct Shell {
    pub(in crate::pages::dashboard) guild_id: String,
    guild: Server,
    pub(in crate::pages::dashboard) guilds: Vec<Server>,
    /// The staff's server from the main one, or the other way.
    paired: Option<Paired>,
    home: String,
    pub(in crate::pages::dashboard) menu: Menu,
    /// As saved, those of a closed page too: `sidebar.js` adds to them.
    pub(super) favorites: Vec<String>,
    /// The days left of a free trial, for who sees the billing.
    trial: Option<Trial>,
    inbox: Inbox,
    account: Account,
    text: Texts,
    /// The notifications left to read, by server.
    #[serde(skip)]
    pub(in crate::pages::dashboard) unread: HashMap<String, i64>,
}

#[derive(Clone, Serialize)]
pub(in crate::pages::dashboard) struct Server {
    pub(in crate::pages::dashboard) id: String,
    pub(in crate::pages::dashboard) name: String,
    icon_url: Option<String>,
    href: String,
    current: bool,
}

#[derive(Serialize)]
struct Paired {
    label: String,
    title: String,
    href: String,
}

#[derive(Serialize)]
struct Trial {
    text: String,
    href: String,
}

#[derive(Serialize)]
struct Inbox {
    href: String,
    label: String,
    /// `None` when all is read.
    count: Option<String>,
}

#[derive(Serialize)]
struct Account {
    name: String,
    avatar_url: Option<String>,
    /// Their highest role and the server.
    detail: String,
    profile: String,
    space: String,
    settings: String,
    menu_label: String,
}

impl Shell {
    pub fn server_name(&self) -> &str {
        &self.guild.name
    }

    pub fn member_name(&self) -> &str {
        &self.account.name
    }

    /// Switching servers then stays on `page`, which isn't in the dashboard.
    pub fn stay_on(&mut self, page: &str) {
        for guild in &mut self.guilds {
            guild.href = format!("{page}?guild={}", guild.id);
        }
    }
}

/// The shell of the page `path`, with the state it is made from; `None` for a
/// server the database doesn't know.
pub async fn load(
    engine: &AEngine,
    member: &InGuild,
    path: &str,
) -> Result<Option<(Shell, Overview)>, Failure> {
    let (id, session) = (member.guild_id.as_str(), &member.session);
    let guilds = async {
        let reachable = Reachable::ask(&engine.db, session, false).await?;
        let guilds = reachable.open_guilds(&engine.db, session).await?;
        Ok::<_, Failure>(Servers::among(&guilds, id))
    };
    let rest = async {
        let read = tokio::try_join!(
            state::overview(&engine.db, member),
            setup::is_done(&engine.db, id),
            notifications::unread(&engine.db, &session.user_id),
            access::is_bot_admin(&engine.db, &session.user_id),
        );
        read.map_err(Failure::from)
    };
    let (servers, (state, setup_done, unread, is_bot_admin)) = tokio::try_join!(guilds, rest)?;
    let Some(state) = state else {
        return Ok(None);
    };
    let state: Overview = serde_json::from_value(state)?;

    let menu = Reader {
        guild_id: id,
        path,
        state: &state,
        is_admin: member.access.can_manage_settings(),
        is_bot_admin,
        sees_billing: servers.sees_billing,
        setup_done,
    }
    .menu();
    let guild = servers
        .list
        .iter()
        .find(|guild| guild.current)
        .cloned()
        .unwrap_or_else(|| Server {
            id: id.to_string(),
            name: state.guild_name.clone(),
            icon_url: None,
            href: home_of(id),
            current: true,
        });
    let trial = trial_text(state.trial_ends_at)
        .filter(|_| servers.sees_billing)
        .map(|text| Trial {
            text,
            href: link_to(id, "/billing"),
        });
    let shell = Shell {
        guild_id: id.to_string(),
        account: Account {
            name: session.username.clone(),
            avatar_url: image_url("avatars", &session.user_id, session.avatar.as_deref()),
            detail: match state.member.as_ref().and_then(Member::highest_role) {
                Some(role) => format!("{role} · {}", guild.name),
                None => guild.name.clone(),
            },
            profile: link_to(id, &format!("/profile/{}", session.user_id)),
            space: link_to(id, "/me"),
            settings: link_to(id, "/userSettings"),
            menu_label: text_with("nbx_open_profile_named", &[("name", &session.username)]),
        },
        guild,
        guilds: servers.list,
        paired: servers.paired,
        home: home_of(id),
        menu,
        favorites: state.sidebar_favorites.clone(),
        trial,
        inbox: Inbox::of(id, unread.values().sum()),
        text: texts(TEXTS),
        unread,
    };
    Ok(Some((shell, state)))
}

/// The servers to switch to.
struct Servers {
    list: Vec<Server>,
    paired: Option<Paired>,
    sees_billing: bool,
}

impl Servers {
    fn among(guilds: &[OpenGuild], id: &str) -> Self {
        let here = guilds.iter().find(|guild| guild.id == id);
        let paired = here
            .and_then(|here| here.paired_guild_id.as_deref())
            .and_then(|paired| guilds.iter().find(|guild| guild.id == paired))
            .map(|paired| Paired {
                label: text(if paired.is_staff_server {
                    "navbar_staff_server"
                } else {
                    "navbar_main_server"
                }),
                title: text_with("nav_switch_to_paired", &[("name", paired.name)]),
                href: home_of(paired.id),
            });
        Self {
            list: guilds
                .iter()
                .map(|guild| Server {
                    id: guild.id.to_string(),
                    name: guild.name.to_string(),
                    icon_url: image_url("icons", guild.id, guild.icon),
                    href: home_of(guild.id),
                    current: guild.id == id,
                })
                .collect(),
            paired,
            sees_billing: here.is_some_and(|here| here.billing_access),
        }
    }
}

impl Member {
    fn highest_role(&self) -> Option<&str> {
        self.roles
            .iter()
            .filter(|role| !role.managed && role.name != "@everyone")
            .max_by_key(|role| role.position)
            .map(|role| role.name.as_str())
    }
}

impl Inbox {
    fn of(guild_id: &str, unread: i64) -> Self {
        Self {
            href: link_to(guild_id, "/notifications"),
            label: match unread {
                0 => text("nav_inbox"),
                _ => counted(unread, "home_notifications_one", "home_notifications_count"),
            },
            count: match unread {
                0 => None,
                1..=MOST_COUNTED => Some(unread.to_string()),
                _ => Some(format!("{MOST_COUNTED}+")),
            },
        }
    }
}

/// `None` without a trial, or once it is over.
fn trial_text(ends_at: Option<DateTime<Utc>>) -> Option<String> {
    let left = ends_at? - Utc::now();
    if left < TimeDelta::zero() {
        return None;
    }
    let days = left.num_days() + 1;
    Some(if days <= 1 {
        text("nav_trial_last_day")
    } else {
        text_with("nav_trial_days_left", &[("n", &days.to_string())])
    })
}

/// The image `hash` of a server (`icons`) or a member (`avatars`); an animated
/// one starts with `a_`.
pub(in crate::pages) fn image_url(kind: &str, id: &str, hash: Option<&str>) -> Option<String> {
    let hash = hash.map(str::trim).filter(|hash| !hash.is_empty())?;
    let extension = if hash.starts_with("a_") { "gif" } else { "png" };
    Some(format!("{DISCORD_IMAGES}/{kind}/{id}/{hash}.{extension}"))
}
