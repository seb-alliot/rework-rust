//! The windows of time during which the points count more.
use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::answer::{Event, Overview};
use crate::{
    formulaires::prestige::RankingEvent,
    pages::dashboard::shared::{
        form_choices::Choice,
        translated_texts::{date_and_time, text, text_with},
    },
};

/// The kinds of events, named as Discord's commands name them.
const KINDS: [(&str, &str); 4] = [
    ("MESSAGE_RUSH", "Message Rush"),
    ("REACTION_STORM", "Reaction Storm"),
    ("VOCAL_TIME", "Vocal Time"),
    ("CUSTOM", "Custom"),
];

/// The name an event of this `kind` takes when it is given none.
pub fn usual_name(kind: &str) -> Option<&'static str> {
    KINDS
        .into_iter()
        .find_map(|(id, name)| (id == kind).then_some(name))
}

#[derive(Serialize)]
pub struct Events {
    form: RankingEvent,
    kinds: [(&'static str, &'static str); 4],
    channels: Vec<Choice>,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    id: String,
    status: String,
    /// `success`, `primary`, `danger` or `quiet`.
    tone: &'static str,
    title: String,
    period: String,
    result: String,
    /// It hasn't ended.
    may_cancel: bool,
}

pub fn load(
    overview: &Overview,
    channels: Option<Vec<Choice>>,
    zone: &Tz,
    request: &Page,
) -> Events {
    let mut form = request.form::<RankingEvent>(RankingEvent::NAME);
    form.forms_mut().clear_values();
    Events {
        form,
        kinds: KINDS,
        channels: channels.unwrap_or_default(),
        rows: overview
            .events
            .iter()
            .map(|event| Row::of(event, zone))
            .collect(),
    }
}

impl Row {
    fn of(event: &Event, zone: &Tz) -> Self {
        let (status, tone) = match event.status.as_str() {
            "RUNNING" => ("prg_event_status_running", "success"),
            "SCHEDULED" => ("prg_event_status_scheduled", "primary"),
            "CANCELLED" => ("prg_event_status_cancelled", "danger"),
            _ => ("prg_event_status_ended", "quiet"),
        };
        Self {
            id: event.id.clone(),
            status: text(status),
            tone,
            title: format!("{} · ×{}", event.name, event.multiplier),
            period: format!(
                "{} → {}",
                date_and_time(&event.starts_at, zone),
                date_and_time(&event.ends_at, zone)
            ),
            result: text_with(
                "prg_event_result",
                &[
                    ("participants", &event.participants.to_string()),
                    ("bonus", &event.bonus_rp_granted.to_string()),
                ],
            ),
            may_cancel: matches!(event.status.as_str(), "SCHEDULED" | "RUNNING"),
        }
    }
}
