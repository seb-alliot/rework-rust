//! The history of the servers that agreed to it, sent again to AegisAI: how far
//! each is, as `AegisTrainingSync.svelte`.
use runique::prelude::*;

use super::answers::{Trained, Training};
use crate::pages::{
    administration::figures::{ago, compact},
    dashboard::shared::translated_texts::{counted, number, text, text_with},
};

#[derive(Serialize)]
pub struct TrainingCard {
    failure: Option<String>,
    rows: Vec<TrainingRow>,
    /// Why they can't all be sent; none when they can.
    stopped: Option<String>,
    question: String,
    is_configured: bool,
}

#[derive(Serialize)]
struct TrainingRow {
    id: String,
    name: String,
    progress: String,
    error: Option<String>,
    state: String,
    tone: &'static str,
    is_running: bool,
    /// Running, or about to.
    is_active: bool,
    can_resume: bool,
    action: String,
    question: String,
    yes: String,
}

impl TrainingCard {
    pub fn of(read: Result<Training, String>) -> Self {
        let (training, failure) = match read {
            Ok(training) => (training, None),
            Err(why) => (Training::default(), Some(why)),
        };
        let idle = training.guilds.iter().filter(|server| !server.is_active());
        let idle = idle.count() as i64;
        let servers = counted(idle, "cns_usr_servers_one", "cns_usr_servers_many");
        let stopped = if !training.configured {
            Some("cns_ai_training_no_key")
        } else if idle == 0 {
            Some("cns_ai_training_idle")
        } else {
            None
        };
        Self {
            failure,
            rows: training.guilds.into_iter().map(TrainingRow::of).collect(),
            stopped: stopped.map(text),
            question: question(&servers),
            is_configured: training.configured,
        }
    }
}

fn question(target: &str) -> String {
    text_with("cns_ai_training_question", &[("target", target)])
}

impl Trained {
    fn is_active(&self) -> bool {
        matches!(self.status.as_str(), "IN_PROGRESS" | "PENDING")
    }

    fn can_resume(&self) -> bool {
        matches!(self.status.as_str(), "FAILED" | "INTERRUPTED")
    }

    /// `salon 3/12 · 4 210 messages lus · 4 100 envoyés en file · #général`.
    fn progress(&self) -> String {
        if self.status == "NEVER" {
            let when = ago(self.consent_at.as_ref());
            return text_with("cns_ai_training_agreed", &[("when", &when)]);
        }
        let mut parts = Vec::new();
        if self.channels_total > 0 {
            let at = self.channels_done + i64::from(self.is_active());
            let at = number(at.min(self.channels_total));
            let total = number(self.channels_total);
            let named = [("n", at.as_str()), ("total", total.as_str())];
            parts.push(text_with("cns_ai_training_channel", &named));
        }
        let read = compact(self.scanned);
        parts.push(text_with("cns_ai_training_read", &[("n", &read)]));
        let queued = compact(self.queued);
        parts.push(text_with("cns_ai_training_queued", &[("n", &queued)]));
        if let Some(channel) = self.current_channel.as_ref().filter(|_| self.is_active()) {
            parts.push(format!("#{channel}"));
        }
        if self.status == "COMPLETED" {
            let when = ago(self.completed_at.as_ref());
            parts.push(text_with("cns_ai_training_finished", &[("when", &when)]));
        }
        if self.channels_skipped > 0 {
            parts.push(counted(
                self.channels_skipped,
                "cns_ai_training_skipped_one",
                "cns_ai_training_skipped_many",
            ));
        }
        parts.join(" · ")
    }
}

impl TrainingRow {
    fn of(server: Trained) -> Self {
        let (state, tone) = match server.status.as_str() {
            "PENDING" => ("cns_ai_training_pending", "neutral"),
            "IN_PROGRESS" => ("cns_ai_training_progress", "primary"),
            "COMPLETED" => ("cns_ai_training_completed", "success"),
            "FAILED" => ("cns_ai_training_failed", "danger"),
            "CANCELLED" => ("cns_ai_training_cancelled", "neutral"),
            "INTERRUPTED" => ("cns_ai_training_interrupted", "warning"),
            _ => ("cns_ai_training_never", "neutral"),
        };
        let can_resume = server.can_resume();
        let name = server.name.clone();
        let name = name.unwrap_or_else(|| server.guild_id.clone());
        Self {
            progress: server.progress(),
            state: text(state),
            tone,
            is_running: server.status == "IN_PROGRESS",
            is_active: server.is_active(),
            can_resume,
            action: text(if can_resume {
                "cns_ai_training_resume"
            } else if server.status == "NEVER" {
                "cns_ai_training_start"
            } else {
                "cns_ai_training_again"
            }),
            yes: text(if can_resume {
                "cns_ai_training_resume"
            } else {
                "cns_ai_training_start"
            }),
            question: question(&name),
            error: server.error.filter(|error| !error.is_empty()),
            id: server.guild_id,
            name,
        }
    }
}
