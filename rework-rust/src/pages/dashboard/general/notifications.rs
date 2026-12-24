//! `/dashboard/{guild_id}/notifications`: the member's inbox, all their servers
//! together.
pub mod writes;

use runique::prelude::serde_json::Value;
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use crate::pages::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, ago, number, text, text_with, texts},
    },
};
use crate::{
    common::{format::iso_date, response::Failure},
    entities::notification::Model,
    notifications::{CATEGORIES, InboxQuery, is_category, read_inbox},
    user::guilds::{self, Guild},
};

const TEMPLATE: &str = "pages/dashboard/general/notifications.html";
/// What its filters and its buttons change, for htmx.
const PART: &str = "pages/dashboard/general/_notifications_content.html";
const PATH: &str = "/notifications";

const UNREAD: &str = "unread";
const ARCHIVED: &str = "archived";

const TEXTS: &[&str] = &[
    "nav_inbox",
    "notif_mark_all_read",
    "ntf_archive",
    "ntf_delete",
    "ntf_empty_desc",
    "ntf_empty_title",
    "ntf_filter_category",
    "ntf_filter_server",
    "ntf_load_more",
    "ntf_mark_read",
    "ntf_mark_unread",
    "ntf_open",
    "ntf_page_desc",
    "ntf_qa_approve",
    "ntf_qa_reject",
    "ntf_settings",
    "ntf_unarchive",
];

/// What `pages/dashboard/general/notifications.html` shows.
#[derive(Serialize)]
struct NotificationsPage {
    /// Alone, it comes with the bell of the top bar.
    is_part: bool,
    here: String,
    has_unread: bool,
    tabs: Vec<Tab>,
    /// The filters picked, empty for all.
    status: &'static str,
    guild: String,
    category: String,
    guilds: Vec<Choice>,
    categories: Vec<Choice>,
    notifications: Vec<Notification>,
    /// The address of the following ones.
    next: Option<String>,
    settings: String,
    text: Texts,
}

#[derive(Serialize)]
struct Tab {
    label: String,
    href: String,
    active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<String>,
}

#[derive(Serialize)]
struct Choice {
    value: String,
    label: String,
}

#[derive(Serialize)]
struct Notification {
    id: String,
    title: String,
    message: String,
    icon: &'static str,
    tone: &'static str,
    family: String,
    family_icon: &'static str,
    guild: String,
    date: String,
    age: String,
    is_read: bool,
    is_archived: bool,
    /// How many it stands for, when several were grouped.
    grouped: Option<String>,
    href: Option<String>,
    asks_decision: bool,
}

/// A request to accept or refuse from the inbox: `field` holds the answer in
/// what the bot receives at `url`.
struct Decision {
    url: String,
    field: &'static str,
}

/// The filters of the inbox, as its addresses write them.
#[derive(Clone, Copy)]
struct Filters<'a> {
    status: &'static str,
    guild: Option<&'a str>,
    category: Option<&'a str>,
}

pub async fn notifications(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<InboxQuery>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked).await
}

async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &InboxQuery,
) -> Result<Response, Failure> {
    let inbox = async {
        read_inbox(&engine.db, &visit.member.session.user_id, asked)
            .await
            .map_err(Failure::from)
    };
    let (shell, inbox) = tokio::try_join!(page_frame::load(engine, &visit.member, PATH), inbox)?;
    let Some((shell, _)) = shell else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };

    let names = GuildNames::for_inbox(&shell, &inbox.notifications).await;
    let filters = Filters::picked(asked);
    let is_part = is_from_htmx(&request.headers);
    let page = NotificationsPage {
        is_part,
        here: link_to(&shell.guild_id, PATH),
        has_unread: !shell.unread.is_empty(),
        tabs: filters.tabs(&shell),
        status: filters.status,
        guild: filters.guild.unwrap_or_default().to_string(),
        category: filters.category.unwrap_or_default().to_string(),
        guilds: names.choices(filters.guild),
        categories: category_choices(),
        next: inbox
            .next
            .map(|cursor| format!("{}&cursor={cursor}", filters.address(&shell.guild_id))),
        notifications: inbox
            .notifications
            .into_iter()
            .map(|entry| Notification::of(entry, &names))
            .collect(),
        settings: link_to(&shell.guild_id, "/userSettings"),
        text: texts(TEXTS),
    };
    let template = if is_part { PART } else { TEMPLATE };
    Ok(render_page(request, template, Some(&shell), "inbox", &page))
}

impl<'a> Filters<'a> {
    fn picked(asked: &'a InboxQuery) -> Self {
        Self {
            status: match asked.status.as_deref() {
                Some(UNREAD) => UNREAD,
                Some(ARCHIVED) => ARCHIVED,
                _ => "",
            },
            guild: asked.guild.as_deref(),
            category: asked.category.as_deref().filter(|name| is_category(name)),
        }
    }

    /// The inbox of the page's server `guild_id`, with these filters. Nothing to
    /// escape: they are known names and an identifier made of digits.
    fn address(&self, guild_id: &str) -> String {
        let mut address = link_to(guild_id, &format!("{PATH}?status={}", self.status));
        for (name, value) in [("guild", self.guild), ("category", self.category)] {
            if let Some(value) = value {
                address.push_str(&format!("&{name}={value}"));
            }
        }
        address
    }

    fn tabs(self, shell: &Shell) -> Vec<Tab> {
        let unread: i64 = shell.unread.values().sum();
        [
            ("", "ntf_status_inbox"),
            (UNREAD, "ntf_status_unread"),
            (ARCHIVED, "ntf_status_archived"),
        ]
        .into_iter()
        .map(|(status, label)| Tab {
            label: text(label),
            href: Self { status, ..self }.address(&shell.guild_id),
            active: status == self.status,
            count: (status == UNREAD && unread > 0).then(|| number(unread)),
        })
        .collect()
    }
}

/// The names of the servers the notifications come from: the member's, then
/// those of the bot for a server they can no longer open.
struct GuildNames<'a> {
    shell: &'a Shell,
    of_bot: Option<guilds::Guilds>,
}

impl<'a> GuildNames<'a> {
    async fn for_inbox(shell: &'a Shell, notifications: &[Model]) -> Self {
        let mut names = Self {
            shell,
            of_bot: None,
        };
        let shown = notifications.iter().map(|entry| &entry.guild_id);
        if shown
            .chain(shell.unread.keys())
            .any(|id| names.find(id).is_none())
        {
            names.of_bot = guilds::of_bot()
                .await
                .inspect_err(|error| tracing::warn!(%error, "noms des serveurs indisponibles"))
                .ok();
        }
        names
    }

    fn find(&self, id: &str) -> Option<&str> {
        let own = self.shell.guilds.iter().find(|guild| guild.id == id);
        own.map(|guild| guild.name.as_str()).or_else(|| {
            let guilds: &[Guild] = self.of_bot.as_deref()?;
            let guild = guilds.iter().find(|guild| guild.id == id)?;
            Some(guild.name.as_str())
        })
    }

    /// The name of a server, else its identifier.
    fn name(&self, id: &str) -> String {
        self.find(id).unwrap_or(id).to_string()
    }

    /// The servers to filter by: the member's, those with something to read, and
    /// the one picked.
    fn choices(&self, picked: Option<&str>) -> Vec<Choice> {
        let mut ids: Vec<&str> = self.shell.guilds.iter().map(|g| g.id.as_str()).collect();
        for id in self.shell.unread.keys().map(String::as_str).chain(picked) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        std::iter::once(Choice::all("ntf_all_servers"))
            .chain(ids.into_iter().map(|id| Choice {
                value: id.to_string(),
                label: self.name(id),
            }))
            .collect()
    }
}

impl Choice {
    fn all(label: &str) -> Self {
        Self {
            value: String::new(),
            label: text(label),
        }
    }
}

fn category_choices() -> Vec<Choice> {
    std::iter::once(Choice::all("ntf_all_categories"))
        .chain(CATEGORIES.iter().map(|category| Choice {
            value: (*category).to_string(),
            label: text(&format!("ntf_cat_{category}")),
        }))
        .collect()
}

impl Notification {
    fn of(entry: Model, names: &GuildNames) -> Self {
        let (icon, tone) = severity_look(&entry.notification_type);
        let category = if is_category(&entry.category) {
            entry.category.as_str()
        } else {
            "system"
        };
        Self {
            icon,
            tone,
            family: text(&format!("ntf_cat_{category}")),
            family_icon: category_icon(category),
            guild: names.name(&entry.guild_id),
            date: iso_date(&entry.updated_at),
            age: ago(&entry.updated_at.and_utc()),
            is_read: entry.is_read,
            is_archived: entry.archived_at.is_some(),
            grouped: (entry.count > 1)
                .then(|| text_with("ntf_grouped", &[("count", &number(entry.count.into()))])),
            href: entry
                .link
                .as_deref()
                .and_then(|link| safe_link(&entry.guild_id, link)),
            asks_decision: Decision::asked_by(&entry).is_some(),
            id: entry.id,
            title: entry.title,
            message: entry.message,
        }
    }
}

impl Decision {
    /// The absence or resignation the notification asks about, unless it is
    /// put away.
    fn asked_by(entry: &Model) -> Option<Self> {
        if entry.archived_at.is_some() {
            return None;
        }
        let (key, path, field) = match entry.kind.as_str() {
            "planning.absence_pending" | "planning.absence_requested" => {
                ("absenceId", "absences", "status")
            }
            "staff.resignation_requested" => ("resignationId", "staff/resignations", "action"),
            _ => return None,
        };
        let id = entry.data.as_ref()?.get(key).and_then(Value::as_str)?;
        // It becomes a part of an address.
        let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        (!id.is_empty() && id.chars().all(is_plain)).then(|| Self {
            url: format!("/api/dashboard/guilds/{}/{path}/{id}", entry.guild_id),
            field,
        })
    }
}

/// The page a notification opens, on its own server. A link that is neither a
/// page of the dashboard nor `https` (`javascript:`…) isn't shown.
fn safe_link(guild_id: &str, link: &str) -> Option<String> {
    if link.starts_with('/') && !link.starts_with("//") && !link.contains('\\') {
        return Some(link_to(guild_id, link));
    }
    link.starts_with("https://").then(|| link.to_string())
}

/// The icon and tone of a severity.
fn severity_look(severity: &str) -> (&'static str, &'static str) {
    match severity {
        "SUCCESS" => ("check-circle", "success"),
        "WARNING" => ("alert-triangle", "warning"),
        "ERROR" => ("alert-circle", "danger"),
        "CRITICAL" => ("alert-octagon", "danger"),
        _ => ("info", "primary"),
    }
}

fn category_icon(category: &str) -> &'static str {
    match category {
        "staff" => "user-check",
        "planning" => "calendar",
        "recruitment" => "users",
        "moderation" => "shield",
        "security" => "lock",
        "tickets" => "ticket",
        "community" => "sparkles",
        _ => "cpu",
    }
}
