//! The boosts of XP the server plans: the bot applies them and announces them.
use runique::{
    chrono::TimeDelta,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use base_web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, server_choices, server_clock::clock_of};
use guild_core::access::Own;
use guild_leveling::boosts;
use tools::{
    answers::route_answers::read_answer,
    forms::{form_choices::Choice, htmx_forms::sent_field},
    writing::{
        clock::{Clock, read_field},
        local_dates::{DatedText, LocalDate, Written},
        translated_texts::{decimal, text, text_with},
    },
};

const MIN_MULTIPLIER: f64 = 1.1;
const MAX_MULTIPLIER: f64 = 5.0;
const MOST_DAYS: i64 = 31;
const LONGEST_LABEL: usize = 80;
const USUAL_MULTIPLIER: &str = "2";

/// `/leveling/boosts`, as its route answers it.
#[derive(Deserialize)]
struct Answer {
    boosts: Vec<Boost>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Boost {
    id: String,
    multiplier: f64,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
    label: Option<String>,
    announce_channel_id: Option<String>,
}

/// What `components/member_levels/xp_boosts.html` shows.
#[derive(Serialize)]
pub struct Boosts {
    items: Vec<ShownBoost>,
    channels: Vec<Choice>,
    draft: Draft,
    limits: Limits,
    /// Why the draft is refused.
    error: Option<String>,
}

#[derive(Serialize)]
struct ShownBoost {
    id: String,
    multiplier: String,
    label: Option<String>,
    period: DatedText,
    /// The channel that tells of it, in a sentence.
    announced: Option<String>,
    status: &'static str,
    status_label: String,
}

/// What the form holds, as its fields were written.
#[derive(Serialize)]
pub struct Draft {
    multiplier: String,
    label: String,
    starts_at: String,
    ends_at: String,
    channel_id: String,
}

#[derive(Serialize)]
struct Limits {
    min: f64,
    max: f64,
    label: usize,
}

impl Boosts {
    /// `refused`: the draft that was, and why.
    pub async fn load(
        visit: &Visit,
        clock: &Clock,
        channels: Option<Vec<Choice>>,
        refused: Option<(Draft, String)>,
    ) -> Self {
        let answer =
            read_answer::<Answer>(boosts::read(visit.engine(), Own(visit.member.clone()))).await;
        let channels = channels.unwrap_or_default();
        let items = answer.map(|answer| answer.boosts).unwrap_or_default();
        let (draft, error) = match refused {
            Some((draft, why)) => (draft, Some(why)),
            None => (Draft::usual(), None),
        };
        Self {
            items: items
                .into_iter()
                .map(|boost| ShownBoost::of(boost, clock, &channels))
                .collect(),
            channels,
            draft,
            limits: Limits {
                min: MIN_MULTIPLIER,
                max: MAX_MULTIPLIER,
                label: LONGEST_LABEL,
            },
            error,
        }
    }

    /// The same, when nothing else of the tab is read.
    pub async fn alone(
        engine: &AEngine,
        visit: &Visit,
        refused: Option<(Draft, String)>,
    ) -> Result<Self, Failure> {
        let clock = clock_of(engine, visit).await?;
        let channels = server_choices::writable_channels(visit).await;
        Ok(Self::load(visit, &clock, channels, refused).await)
    }
}

impl ShownBoost {
    fn of(boost: Boost, clock: &Clock, channels: &[Choice]) -> Self {
        let (status, status_label) = if clock.now < boost.starts_at {
            ("upcoming", "lv_boost_status_upcoming")
        } else if clock.now < boost.ends_at {
            ("active", "lv_boost_status_active")
        } else {
            ("ended", "lv_boost_status_ended")
        };
        let moment = |date| LocalDate::of(date, Written::DayAndTime, &clock.zone);
        let period = text("lv_boost_period")
            .replace("{start}", "{date}")
            .replace("{end}", "{time}");
        let channel = boost
            .announce_channel_id
            .and_then(|id| channels.iter().find(|channel| channel.id == id));
        Self {
            id: boost.id,
            multiplier: decimal(boost.multiplier, 2),
            label: boost.label,
            period: DatedText::said_at_time(
                &period,
                moment(&boost.starts_at),
                moment(&boost.ends_at),
            ),
            announced: channel
                .map(|channel| text_with("lv_boost_announced_in", &[("channel", &channel.name)])),
            status,
            status_label: text(status_label),
        }
    }
}

impl Draft {
    /// Twice the XP, from now on: the browser writes the end, in 48 hours.
    fn usual() -> Self {
        Self {
            multiplier: USUAL_MULTIPLIER.to_string(),
            label: String::new(),
            starts_at: String::new(),
            ends_at: String::new(),
            channel_id: String::new(),
        }
    }

    pub fn sent(request: &Page) -> Self {
        let sent = |name: &str| sent_field(request, name).trim().to_string();
        Self {
            multiplier: sent("multiplier"),
            label: sent("label"),
            starts_at: sent("starts_at"),
            ends_at: sent("ends_at"),
            channel_id: sent("channel_id"),
        }
    }

    /// What the route is asked for, or why it would refuse it. `clock`: that of the browser.
    pub fn asked(&self, clock: &Clock) -> Result<Value, String> {
        let multiplier = self.multiplier.parse::<f64>().unwrap_or_default();
        let multiplier = (multiplier * 100.0).round() / 100.0;
        if !(MIN_MULTIPLIER..=MAX_MULTIPLIER).contains(&multiplier) {
            let (min, max) = (MIN_MULTIPLIER.to_string(), MAX_MULTIPLIER.to_string());
            return Err(text_with(
                "lv_boost_err_multiplier",
                &[("min", &min), ("max", &max)],
            ));
        }
        let instant = |field: &str| read_field(field).map(|written| clock.instant(written));
        let start = if self.starts_at.is_empty() {
            Some(clock.now)
        } else {
            instant(&self.starts_at)
        };
        let (Some(start), Some(end)) = (start, instant(&self.ends_at)) else {
            return Err(text("lv_boost_err_period"));
        };
        // One in the past starts now.
        let start = start.max(clock.now);
        if end <= start {
            return Err(text("lv_boost_err_period"));
        }
        if end - start > TimeDelta::days(MOST_DAYS) {
            let days = MOST_DAYS.to_string();
            return Err(text_with("lv_boost_err_too_long", &[("days", &days)]));
        }
        Ok(json!({
            "multiplier": multiplier,
            "startsAt": start,
            "endsAt": end,
            "label": self.label,
            "announceChannelId": Some(&self.channel_id).filter(|id| !id.is_empty()),
        }))
    }
}
