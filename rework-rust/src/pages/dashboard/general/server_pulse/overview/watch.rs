//! The warning sent when the score drops.
use runique::prelude::*;

use crate::answer::Alerting;
use guild_analytics as analytics;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::form_choices::{self, Choice},
    page::{member_visit::Visit, page_links::link_to},
    writing::translated_texts::{decimal, text_with},
};

/// In percent, against the week before.
const DROPS: [&str; 3] = ["10", "15", "25"];

const USUAL_DROP: &str = "15";

/// The card that warns when the score drops, through a rule of Analytics.
#[derive(Serialize)]
pub struct Watch {
    rules: Vec<WatchRule>,
    /// `None` for who can't add one.
    form: Option<WatchForm>,
    manage: String,
}

#[derive(Serialize)]
struct WatchRule {
    text: String,
    enabled: bool,
}

#[derive(Serialize)]
struct WatchForm {
    drops: Vec<Drop>,
    drop: &'static str,
    channels: Vec<Choice>,
    staff: Vec<Choice>,
}

#[derive(Serialize)]
struct Drop {
    value: &'static str,
    label: String,
    icon: Option<&'static str>,
    title: Option<String>,
}

impl Watch {
    pub async fn read(visit: &Visit) -> Self {
        let form = async {
            if !visit.member.access.can_manage_settings() {
                return None;
            }
            let (channels, staff) = tokio::join!(
                form_choices::writable_channels(visit),
                form_choices::staff(visit)
            );
            Some(WatchForm::with(channels.unwrap_or_default(), staff))
        };
        let (alerting, form) = tokio::join!(
            read_answer::<Alerting>(analytics::kept::alerts::read(
                visit.engine(),
                visit.member.clone()
            )),
            form
        );
        Self {
            rules: alerting
                .into_iter()
                .flat_map(|alerting| alerting.rules)
                .filter(|rule| rule.metric == "pulseScore")
                .map(|rule| WatchRule {
                    text: text_with(
                        "pulse_watch_rule",
                        &[("threshold", &decimal(rule.threshold, 1))],
                    ),
                    enabled: rule.enabled,
                })
                .collect(),
            form,
            manage: link_to(visit.guild_id(), "/analytics/alerts"),
        }
    }
}

impl WatchForm {
    fn with(channels: Vec<Choice>, staff: Vec<Choice>) -> Self {
        Self {
            drops: DROPS
                .into_iter()
                .map(|value| Drop {
                    value,
                    label: format!("{value} %"),
                    icon: None,
                    title: None,
                })
                .collect(),
            drop: USUAL_DROP,
            channels,
            staff,
        }
    }
}
