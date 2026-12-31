//! The messages sent, one by one.
use runique::{
    chrono_tz::Tz,
    prelude::{
        serde_json::{self, Value},
        *,
    },
};

use super::{
    Asked, address_with,
    bot_answers::{Deliveries, Delivery, Webhook},
    filtered,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_outgoing_webhooks::log;
use tools::writing::translated_texts::{day_and_time, number, text, text_with};

/// How a delivery ended: the word in the database, its text, its tone.
pub(super) const OUTCOMES: [(&str, &str, &str); 3] = [
    ("SUCCESS", "owh_delivery_success", "success"),
    ("FAILED", "owh_delivery_failed", "danger"),
    ("PENDING", "owh_delivery_pending", "warning"),
];

/// A delivery, and what sends it again.
#[derive(Serialize)]
pub(super) struct Sent {
    detail: Detail,
    again: String,
    /// Whether its webhook still sends.
    pub(super) enabled: bool,
}

/// What `pages/dashboard/integrations/_webhook_deliveries.html` shows.
#[derive(Serialize)]
pub(super) struct Log {
    lines: Vec<Line>,
    /// Where the next ones are.
    more: Option<String>,
    more_label: String,
}

#[derive(Serialize)]
pub(super) struct Failing {
    pub(super) title: String,
    pub(super) hint: String,
}

#[derive(Serialize)]
struct Line {
    href: String,
    event: String,
    result: String,
    tone: &'static str,
    facts: Vec<String>,
}

#[derive(Serialize)]
struct Detail {
    id: String,
    event: String,
    date: String,
    status: String,
    tone: &'static str,
    code: Option<i64>,
    attempts: i64,
    duration: Option<String>,
    next: Option<String>,
    request: String,
    response: Option<String>,
}

impl Webhook {
    /// Its deliveries, those `asked` for, `address` being that of the page they are in.
    pub(super) async fn log(
        &self,
        engine: &AEngine,
        asked: &Asked,
        address: &str,
        zone: &Tz,
    ) -> Result<Log, Failure> {
        let of_log = log::Asked {
            status: asked.status.clone().unwrap_or_default(),
            cursor: asked.cursor.clone().unwrap_or_default(),
            ..Default::default()
        };
        let deliveries = log::page(&engine.db, &self.id, &of_log).await?;
        let deliveries: Deliveries = serde_json::from_value(deliveries)?;
        Ok(Log {
            lines: deliveries
                .deliveries
                .into_iter()
                .map(|delivery| delivery.line(address, zone))
                .collect(),
            more: deliveries
                .next_cursor
                .map(|cursor| address_with(address, "cursor", &cursor)),
            more_label: text("owh_load_more"),
        })
    }

    /// The delivery `id`, `None` for one it hasn't. `page`: the address of the page.
    pub(super) async fn sent(
        &self,
        engine: &AEngine,
        visit: &Visit,
        asked: &Asked,
        page: &str,
        id: &str,
    ) -> Result<Option<Sent>, Failure> {
        let (delivery, zone) =
            tokio::join!(log::find(&engine.db, &self.id, id), visit.timezone(engine));
        let Some(delivery) = delivery? else {
            return Ok(None);
        };
        let delivery: Delivery = serde_json::from_value(log::delivery_as_json(&delivery))?;
        let zone = zone?;
        let again = format!("{page}/{}/deliveries/{}/redeliver", self.id, delivery.id);
        Ok(Some(Sent {
            detail: delivery.detail(&zone),
            again: filtered(&again, asked.status.as_deref()),
            enabled: self.enabled,
        }))
    }
}

impl Delivery {
    fn outcome(&self) -> (String, &'static str) {
        OUTCOMES
            .into_iter()
            .find(|(name, ..)| *name == self.status)
            .map_or_else(
                || (self.status.clone(), "neutral"),
                |(_, label, tone)| (text(label), tone),
            )
    }

    fn duration(&self) -> Option<String> {
        self.duration_ms.map(|time| format!("{} ms", number(time)))
    }

    /// When it is tried again.
    fn next(&self, zone: &Tz) -> Option<String> {
        self.next_attempt_at
            .as_ref()
            .filter(|_| self.status == "PENDING")
            .map(|date| day_and_time(date, zone))
    }

    fn line(self, address: &str, zone: &Tz) -> Line {
        let (status, tone) = self.outcome();
        Line {
            href: address_with(address, "delivery", &self.id),
            result: self.response_status.map_or(status, |code| code.to_string()),
            tone,
            facts: [
                self.next(zone)
                    .map(|date| text_with("owh_retry_at", &[("date", &date)])),
                (self.attempts > 1)
                    .then(|| text_with("owh_attempts", &[("count", &self.attempts.to_string())])),
                self.duration(),
                Some(day_and_time(&self.created_at, zone)),
            ]
            .into_iter()
            .flatten()
            .collect(),
            event: self.event,
        }
    }

    fn detail(self, zone: &Tz) -> Detail {
        let (status, tone) = self.outcome();
        Detail {
            date: day_and_time(&self.created_at, zone),
            duration: self.duration(),
            next: self.next(zone),
            request: self.payload.as_ref().map(indented).unwrap_or_default(),
            response: self
                .response_body
                .filter(|body| !body.is_empty())
                .map(|body| serde_json::from_str(&body).map_or(body, |json| indented(&json))),
            id: self.id,
            event: self.event,
            status,
            tone,
            code: self.response_status,
            attempts: self.attempts,
        }
    }
}

fn indented(json: &Value) -> String {
    serde_json::to_string_pretty(json).unwrap_or_default()
}
