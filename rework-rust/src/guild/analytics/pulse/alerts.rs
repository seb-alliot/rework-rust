//! What a score calls attention to. The page translates `code` and `params`;
//! the message, in French, is what the bot's own readers show.
use runique::prelude::*;

use super::scoring::{FEWEST_QUESTIONS, Measures, Scores, TOXICITY};
use base_writing::format::rounded;

#[derive(Serialize)]
pub(super) struct Alert {
    #[serde(rename = "type")]
    kind: &'static str,
    code: &'static str,
    severity: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<Params>,
}

/// The numbers its words quote.
#[derive(Default, Serialize)]
struct Params {
    #[serde(skip_serializing_if = "Option::is_none")]
    count: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    joined: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    left: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pct: Option<i64>,
}

impl Params {
    fn count(count: i64) -> Self {
        Self {
            count: Some(count),
            ..Self::default()
        }
    }

    fn percent(share: i64) -> Self {
        Self {
            pct: Some(share),
            ..Self::default()
        }
    }

    fn moves(left: i32, joined: Option<i32>) -> Self {
        Self {
            left: Some(left),
            joined,
            ..Self::default()
        }
    }
}

impl Alert {
    fn new(
        kind: &'static str,
        code: &'static str,
        severity: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            code,
            severity,
            message: message.into(),
            params: None,
        }
    }

    fn with(mut self, params: Params) -> Self {
        self.params = Some(params);
        self
    }
}

pub(super) fn raised_alerts(scores: &Scores, measures: &Measures) -> Vec<Alert> {
    let day = &measures.day;
    // A server just added isn't « asleep »: nothing is known of it yet.
    let is_known =
        day.humans >= 5.0 && (day.messages > 0 || day.voice_minutes > 0 || day.joined > 0);
    if !is_known {
        return vec![Alert::new(
            "data",
            "insufficient_data",
            "info",
            "Pas encore assez de données pour un diagnostic fiable.",
        )];
    }

    let mut alerts = Vec::new();
    about_activity(&mut alerts, scores);
    about_moderation(&mut alerts, scores, measures);
    about_growth(&mut alerts, scores, measures);
    about_engagement(&mut alerts, scores, measures);
    about_health(&mut alerts, scores, measures);
    if scores.activity_score > 75 && scores.engagement_score > 75 && scores.growth_score > 60 {
        alerts.push(Alert::new(
            "positive",
            "excellent",
            "success",
            "Excellente dynamique - le serveur est en pleine forme !",
        ));
    }
    alerts
}

fn about_activity(alerts: &mut Vec<Alert>, scores: &Scores) {
    if scores.activity_score < 30 {
        alerts.push(Alert::new(
            "activity",
            "activity_critical",
            "danger",
            "Activité très faible - le serveur est en sommeil.",
        ));
    } else if scores.activity_score < 50 {
        alerts.push(Alert::new(
            "activity",
            "activity_low",
            "warning",
            "Activité en dessous de la normale du serveur.",
        ));
    }
}

fn about_moderation(alerts: &mut Vec<Alert>, scores: &Scores, measures: &Measures) {
    let day = &measures.day;
    if scores.moderation_score < 35 {
        let alert = Alert::new(
            "moderation",
            "moderation_critical",
            "danger",
            "Taux de sanctions élevé - vérifiez les conflits en cours.",
        );
        alerts.push(alert.with(Params::count(day.sanctions.into())));
    }
    if let Some(rate) = measures.toxicity().filter(|rate| *rate > TOXICITY * 1.5) {
        let share = rounded(100.0 * rate) as i64;
        let alert = Alert::new(
            "moderation",
            "toxicity_high",
            "warning",
            format!("Climat tendu : {share} % de messages jugés toxiques."),
        );
        alerts.push(alert.with(Params::percent(share)));
    }
}

fn about_growth(alerts: &mut Vec<Alert>, scores: &Scores, measures: &Measures) {
    let day = &measures.day;
    if scores.growth_score < 30 {
        let alert = Alert::new(
            "growth",
            "growth_critical",
            "danger",
            "Le serveur perd des membres - analysez les départs.",
        );
        alerts.push(alert.with(Params::moves(day.left, None)));
    } else if scores.growth_score < 45 {
        alerts.push(Alert::new(
            "growth",
            "growth_stagnant",
            "warning",
            "Croissance stagnante.",
        ));
    }
    // As many arrivals as departures: those who come don't stay.
    let departures = f64::from(day.left) / day.humans.max(1.0);
    if departures > 0.01 && day.left >= 3 && day.joined >= day.left {
        let alert = Alert::new(
            "growth",
            "growth_churn",
            "warning",
            format!(
                "{} départs compensés par les arrivées - la rétention est faible.",
                day.left
            ),
        );
        alerts.push(alert.with(Params::moves(day.left, Some(day.joined))));
    }
}

fn about_engagement(alerts: &mut Vec<Alert>, scores: &Scores, measures: &Measures) {
    if scores.engagement_score < 30 {
        alerts.push(Alert::new(
            "engagement",
            "engagement_low",
            "warning",
            "Faible engagement - peu de membres participent activement.",
        ));
    }
    let questions = measures.questions();
    if questions >= FEWEST_QUESTIONS * 2 && measures.unanswered * 2 > questions {
        let share = rounded(100.0 * measures.unanswered as f64 / questions as f64) as i64;
        let alert = Alert::new(
            "engagement",
            "responses_low",
            "warning",
            format!("{share} % des prises de parole restent sans réponse."),
        );
        alerts.push(alert.with(Params::percent(share)));
    }
}

fn about_health(alerts: &mut Vec<Alert>, scores: &Scores, measures: &Measures) {
    if measures.tickets_open > 10 {
        let open = measures.tickets_open;
        let alert = Alert::new(
            "tickets",
            "tickets_backlog",
            "warning",
            format!("{open} tickets ouverts en attente."),
        );
        alerts.push(alert.with(Params::count(open)));
    }
    if measures.channels_unhealthy > 0 && scores.health_score < 45 {
        let channels = measures.channels_unhealthy;
        let alert = Alert::new(
            "health",
            "channels_unhealthy",
            "warning",
            format!("{channels} salons en mauvaise santé détectés."),
        );
        alerts.push(alert.with(Params::count(channels)));
    }
}
