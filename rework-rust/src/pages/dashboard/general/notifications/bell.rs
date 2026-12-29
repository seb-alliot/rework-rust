//! `/dashboard/{guild_id}/notifications/bell`: the bell of the top bar as it is now, with
//! what just came in. `notification_alerts.js` asks for it and announces the news.
use runique::chrono::TimeDelta;
use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::notification::safe_link;
use base_web::response::Failure;
use base_writing::format::iso_date;
use dashboard_frame::{
    layout::page_frame::Inbox,
    visit::member_visit::{Visit, render_page},
};
use entities_settings::notification::Model;
use guild_core::notifications::unread::unread;
use member_notifications::{InboxQuery, read_inbox};
use tools::writing::{plain_messages::plain_message, translated_texts::text};

const TEMPLATE: &str = "pages/dashboard/general/_notifications_bell.html";

/// An older notification is no longer news, even never seen.
const NEWS_FOR: TimeDelta = TimeDelta::minutes(15);

#[derive(Serialize)]
struct Bell {
    inbox: Inbox,
    news: News,
}

#[derive(Serialize)]
struct News {
    /// When the last notification changed, in ISO; empty without any.
    latest: String,
    items: Vec<New>,
    /// What opens one.
    view: String,
    /// `{count}` of them at once.
    many: String,
}

#[derive(Serialize)]
struct New {
    id: String,
    updated_at: String,
    title: String,
    message: String,
    tone: &'static str,
    /// Empty for what leads out of the dashboard.
    href: String,
}

pub async fn bell(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let member = &visit.member.session.user_id;
    let asked = InboxQuery::default();
    let (inbox, unread, zone) = tokio::try_join!(
        read_inbox(&engine.db, member, &asked),
        unread(&engine.db, member),
        visit.timezone(&engine),
    )?;
    let since = Utc::now() - NEWS_FOR;
    let notifications = inbox.notifications;
    let bell = Bell {
        inbox: Inbox::of(visit.guild_id(), unread.values().sum()),
        news: News {
            latest: notifications
                .first()
                .map(|last| iso_date(&last.updated_at))
                .unwrap_or_default(),
            items: notifications
                .into_iter()
                .filter(|entry| !entry.is_read && entry.updated_at.and_utc() > since)
                .map(|entry| New::of(entry, &zone))
                .collect(),
            view: text("notif_toast_view"),
            many: text("notif_desktop_many"),
        },
    };
    Ok(render_page(request, TEMPLATE, None, "bell", &bell))
}

impl New {
    fn of(entry: Model, zone: &Tz) -> Self {
        let link = entry.link.as_deref().unwrap_or("/notifications");
        Self {
            updated_at: iso_date(&entry.updated_at),
            title: plain_message(&entry.title, zone),
            message: plain_message(&entry.message, zone),
            tone: match entry.notification_type.as_str() {
                "SUCCESS" => "SUCCESS",
                "WARNING" => "WARNING",
                "ERROR" | "CRITICAL" => "ERROR",
                _ => "INFO",
            },
            href: safe_link(&entry.guild_id, link)
                .filter(|link| link.starts_with('/'))
                .unwrap_or_default(),
            id: entry.id,
        }
    }
}
