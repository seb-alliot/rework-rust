//! What surrounds the pages of the console: six subjects, the views of the one
//! that is open, and the health of the bot, which `console.js` asks.
use runique::prelude::*;

use base_auth::session::Session;
use tools::{
    people::initial_avatars::{DISCORD_IMAGES, initial_of},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const HOME: &str = "/admin";

struct Space {
    label: &'static str,
    icon: &'static str,
    /// The address of each view and its name.
    views: &'static [(&'static str, &'static str)],
}

static SPACES: [Space; 6] = [
    Space {
        label: "cns_space_home",
        icon: "home",
        views: &[(HOME, "cns_space_home")],
    },
    Space {
        label: "cns_space_servers",
        icon: "server",
        views: &[
            ("/admin/servers", "cns_view_servers"),
            ("/admin/activation", "cns_view_activation"),
            ("/admin/whitelabel", "cns_view_whitelabel"),
            ("/admin/instances", "cns_view_instances"),
            ("/admin/wrapped", "cns_view_wrapped"),
            ("/admin/support-server", "cns_view_support_server"),
        ],
    },
    Space {
        label: "cns_space_analytics",
        icon: "trending-up",
        views: &[
            ("/admin/activity", "cns_view_activity"),
            ("/admin/analytics", "cns_view_acquisition"),
            ("/admin/analytics/revenue", "cns_view_revenue"),
            ("/admin/analytics/segments", "cns_view_segments"),
            ("/admin/analytics/retention", "cns_view_retention"),
            ("/admin/analytics/usage", "cns_view_usage"),
            ("/admin/analytics/modules", "cns_view_modules"),
            ("/admin/analytics/alerts", "cns_view_alerts"),
            ("/admin/billing", "cns_view_billing"),
        ],
    },
    Space {
        label: "cns_space_moderation",
        icon: "shield-check",
        views: &[
            ("/admin/security", "cns_view_security"),
            ("/admin/messages", "cns_view_messages"),
            ("/admin/users", "cns_view_users"),
            ("/admin/linked-accounts", "cns_view_linked_accounts"),
            ("/admin/content", "cns_view_content"),
            ("/admin/sites", "cns_view_sites"),
            ("/admin/gdpr", "cns_view_gdpr"),
        ],
    },
    Space {
        label: "cns_space_comms",
        icon: "megaphone",
        views: &[
            ("/admin/broadcast", "cns_view_broadcast"),
            ("/admin/achievements", "cns_view_achievements"),
            ("/admin/feature-pages", "cns_view_feature_pages"),
            ("/admin/feedback", "cns_view_feedback"),
        ],
    },
    Space {
        label: "cns_space_supervision",
        icon: "activity",
        views: &[
            ("/admin/ai", "cns_view_ai"),
            ("/admin/shards", "cns_view_shards"),
            ("/admin/performance", "cns_view_performance"),
            ("/admin/config", "cns_view_config"),
            ("/admin/audit", "cns_view_audit"),
        ],
    },
];

/// What the script says of the health of the bot.
const SAID: &[&str] = &[
    "cns_health_detail",
    "cns_health_latency",
    "cns_health_memory",
    "cns_health_ok",
    "cns_health_shard_off",
    "cns_health_shards_off",
    "cns_health_unreachable",
];

const TEXTS: &[&str] = &[
    "a11y_command_palette",
    "channel_links_link_copied",
    "cns_admin",
    "cns_health_checking",
    "cns_nav_label",
    "cns_spaces_label",
    "cns_super_admin",
    "common_close",
    "common_copy",
    "common_delete",
    "confirm_impacts_title",
    "cp_hint_navigate",
    "cp_hint_open",
    "cp_no_result",
    "cp_search_ph",
    "d4_dashboard",
    "d4_search_or_navigate",
    "d7_cancel",
    "d7_confirm",
    "d7_confirm_required",
    "d7_type_to_confirm_post",
    "d7_type_to_confirm_pre",
    "mlx_skip",
    "save_failed",
    "sbx_search",
];

#[derive(Serialize)]
struct Link {
    label: String,
    icon: &'static str,
    href: &'static str,
    active: bool,
}

#[derive(Serialize)]
struct Back {
    label: String,
    href: &'static str,
}

/// What `layouts/administration.html` shows around a page.
#[derive(Serialize)]
pub struct Console {
    /// Of the browser's tab.
    title: String,
    heading: String,
    description: String,
    /// In place of the views, for a page under one of them.
    back: Option<Back>,
    spaces: Vec<Link>,
    /// The name of the open one, read out over its views.
    views_label: String,
    views: Vec<Link>,
    username: String,
    avatar_url: Option<String>,
    initial: String,
    said: &'static Texts,
    text: &'static Texts,
}

impl Console {
    /// The frame of the view at `path`, headed by the name of its space.
    pub fn of(session: &Session, path: &str) -> Self {
        let open = SPACES
            .iter()
            .find(|space| space.views.iter().any(|(view, _)| *view == path))
            .unwrap_or(&SPACES[0]);
        let heading = text(open.label);
        let views = open.views.iter().map(|(href, label)| Link {
            label: text(label),
            icon: "",
            href,
            active: *href == path,
        });
        Self {
            title: heading.clone(),
            description: String::new(),
            back: None,
            spaces: SPACES
                .iter()
                .map(|space| Link {
                    label: text(space.label),
                    icon: space.icon,
                    href: space.views[0].0,
                    active: std::ptr::eq(space, open),
                })
                .collect(),
            views_label: heading.clone(),
            // A single view needs no choice.
            views: if open.views.len() > 1 {
                views.collect()
            } else {
                Vec::new()
            },
            heading,
            avatar_url: avatar_of(session),
            initial: initial_of(&session.username),
            username: session.username.clone(),
            said: kept_texts(SAID),
            text: kept_texts(TEXTS),
        }
    }

    /// The frame of an address that is no view: the one it is under stays open,
    /// the home when there is none.
    pub fn around(session: &Session, path: &str) -> Self {
        let is_under = |view: &str| {
            let after = path.strip_prefix(view);
            view != HOME && after.is_some_and(|after| after.starts_with('/'))
        };
        let view = SPACES
            .iter()
            .flat_map(|space| space.views)
            .map(|(view, _)| *view)
            .filter(|view| is_under(view))
            .max_by_key(|view| view.len())
            .unwrap_or(HOME);
        Self::of(session, view)
    }

    pub fn described(self, description: String) -> Self {
        Self {
            description,
            ..self
        }
    }

    /// For a page under the view at `href`, whose link back says `label`.
    pub fn under(
        self,
        href: &'static str,
        label: &str,
        heading: String,
        description: String,
    ) -> Self {
        Self {
            title: heading.clone(),
            heading,
            description,
            back: Some(Back {
                label: text(label),
                href,
            }),
            views: Vec::new(),
            ..self
        }
    }
}

fn avatar_of(session: &Session) -> Option<String> {
    let avatar = session.avatar.as_deref()?;
    let kind = if avatar.starts_with("a_") {
        "gif"
    } else {
        "png"
    };
    let user_id = &session.user_id;
    Some(format!(
        "{DISCORD_IMAGES}avatars/{user_id}/{avatar}.{kind}?size=64"
    ))
}
