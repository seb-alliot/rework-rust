//! Whether the analyses keep up.
use runique::prelude::*;

use crate::{layout::figures::Fact, supervision::ai_supervision::answers::Aegis};
use pages_core::dashboard::shared::writing::translated_texts::text;

/// How many messages wait for each one analysed at once, before it is late.
pub(super) const LATE_FROM: i64 = 20;

/// The share of failures that is too much, once there are a few.
pub(super) const FAILING_FROM: f64 = 0.05;

pub(super) const FEW_FAILURES: f64 = 5.0;

/// Whether the messages are analysed as they come.
#[derive(Serialize)]
pub(super) struct QueueState {
    label: String,
    tone: &'static str,
    is_alarming: bool,
    about: String,
    pub(super) backend: String,
    facts: Vec<Fact>,
}

impl QueueState {
    pub(super) fn of(aegis: Option<&Aegis>) -> Self {
        let Some(aegis) = aegis else {
            return Self {
                label: text("cns_ai_queue_checking"),
                tone: "neutral",
                is_alarming: false,
                about: String::new(),
                backend: String::new(),
                facts: Vec::new(),
            };
        };
        let queue = &aegis.queue;
        let (tone, label, about) = queue.state(aegis.enabled_guilds);
        Self {
            label: text(label),
            tone,
            is_alarming: matches!(tone, "warning" | "danger"),
            about,
            backend: text(match queue.backend.as_str() {
                "redis" => "cns_ai_backend_redis",
                "memory" => "cns_ai_backend_memory",
                _ => "cns_ai_backend_stopped",
            }),
            facts: queue.facts(),
        }
    }
}
