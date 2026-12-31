//! `/pulse`: the health of the server on its last complete day, as the nightly count
//! left it.
use runique::prelude::{serde_json::Value, *};

use super::refuse_outside_servers;
use base_discord::{requests::messages::components::Component, server_content::emojis::Emojis};
use base_writing::format::grouped_number;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{PRIMARY, Panel, SUCCESS},
    sending::calls::CommandCall,
};
use entities_measures::pulse_snapshot::{Entity, Model};

const WARNING: u32 = 0xfee75c;
const DANGER: u32 = 0xed4245;
const BAR_LENGTH: i32 = 8;

/// The alerts with a text of their own; the older ones only have their French one.
const KNOWN_ALERTS: [&str; 13] = [
    "insufficient_data",
    "activity_critical",
    "activity_low",
    "moderation_critical",
    "growth_critical",
    "growth_stagnant",
    "growth_churn",
    "engagement_low",
    "tickets_backlog",
    "toxicity_high",
    "responses_low",
    "channels_unhealthy",
    "excellent",
];

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse_outside_servers(call, "b2_guild_only_short").await;
    };
    call.answer_later().await?;

    let latest = search!(Entity => GuildId eq guild_id, desc DateKey)
        .first(&call.engine.db)
        .await?;
    let emojis = Emojis::of_discord().await;
    let texts = Texts { call, emojis };
    let (color, parts) = match &latest {
        Some(day) => (color_of(day.score), texts.of_day(day)),
        None => (PRIMARY, texts.without_data()),
    };
    let panel = Panel {
        color,
        title: format!(
            "{} {}",
            texts.emojis.draw(":stats:"),
            texts.said("dashboard_title")
        ),
        picture: None,
        parts,
        footer: "Pulse".to_string(),
    };
    call.edit_answer(&panel.drawn(&texts.emojis)).await
}

fn color_of(score: i32) -> u32 {
    match score {
        75.. => SUCCESS,
        50..75 => PRIMARY,
        30..50 => WARNING,
        _ => DANGER,
    }
}

struct Texts<'a> {
    call: &'a CommandCall,
    emojis: Emojis,
}

impl Texts<'_> {
    fn said(&self, name: &str) -> String {
        said(self.call.lang, &format!("c1_pulse_{name}"))
    }

    fn without_data(&self) -> Vec<Component> {
        let (title, why) = (self.said("no_data_title"), self.said("no_data_desc"));
        vec![
            Component::separator(true),
            Component::text(format!("**{title}**\n{why}")),
        ]
    }

    fn of_day(&self, day: &Model) -> Vec<Component> {
        let mut parts = vec![
            Component::separator(true),
            Component::text(self.scores(day)),
            Component::separator(true),
            Component::text(self.metrics(day)),
        ];
        let alerts = day.alerts.as_ref().and_then(Value::as_array);
        if let Some(alerts) = alerts.filter(|alerts| !alerts.is_empty()) {
            let title = self.said("alerts");
            let mut lines = vec![self.emojis.draw(&format!("**:warning: {title}**"))];
            lines.extend(alerts.iter().map(|alert| self.alert(alert)));
            parts.push(Component::separator(true));
            parts.push(Component::text(lines.join("\n")));
        }
        parts
    }

    fn scores(&self, day: &Model) -> String {
        let label = said_with(
            self.call.lang,
            "c1_pulse_day_label",
            &[("date", &day.date_key)],
        );
        let global = self.said("global_score");
        let trend = self.trend(&day.trend, day.trend_delta);
        [
            format!("-# {label}"),
            format!("**{global}** · **{}**/100 {trend}", day.score),
            String::new(),
            self.bar("activity", day.activity_score),
            self.bar("engagement", day.engagement_score),
            self.bar("growth", day.growth_score),
            self.bar("moderation", day.moderation_score),
            self.bar("health", day.health_score),
        ]
        .join("\n")
    }

    fn trend(&self, trend: &str, delta: i32) -> String {
        let points = self.said("pts");
        match trend {
            "UP" => format!("{} +{delta} {points}", self.emojis.draw(":success:")),
            "DOWN" => format!("{} {delta} {points}", self.emojis.draw(":error:")),
            _ => format!("{} {}", self.emojis.draw(":dot:"), self.said("stable")),
        }
    }

    fn bar(&self, name: &str, score: i32) -> String {
        let filled = (score.clamp(0, 100) * BAR_LENGTH + 50) / 100;
        let mut bar = String::new();
        for at in 0..BAR_LENGTH {
            let side = match at {
                0 => "L",
                last if last == BAR_LENGTH - 1 => "R",
                _ => "M",
            };
            let state = if at < filled { "Full" } else { "Empty" };
            bar.push_str(&format!(":bar{state}{side}:"));
        }
        let name = self.said(name);
        let drawn = self.emojis.draw(&format!(":dot: **{name}** · {bar}"));
        format!("{drawn} `{score}/100`")
    }

    fn metrics(&self, day: &Model) -> String {
        let said = |name: &str| self.said(name);
        let grouped = |number: i32| grouped_number(i64::from(number), self.call.lang.code());
        let lines = [
            format!("**:messages: {}**", said("today_metrics")),
            format!(
                ":dot: {}: **{}** · {}: **{} {}**",
                said("messages"),
                grouped(day.total_messages),
                said("voice"),
                grouped(day.total_voice_minutes),
                said("min"),
            ),
            format!(
                ":dot: {}: **{}**/{}",
                said("active_members"),
                day.active_members,
                day.total_members,
            ),
            format!(
                ":dot: {}: **+{}** · {}: **-{}**",
                said("joins"),
                day.members_joined,
                said("leaves"),
                day.members_left,
            ),
            format!(
                ":dot: {}: **{}** · {}: :success: **{}** / :clock: **{}**",
                said("sanctions"),
                day.sanctions_count,
                said("tickets"),
                day.tickets_resolved,
                day.tickets_open,
            ),
            format!(
                ":dot: {}: :online: **{}** {} · :dnd: **{}** {}",
                said("channels"),
                day.channels_healthy,
                said("healthy"),
                day.channels_unhealthy,
                said("to_watch"),
            ),
        ];
        self.emojis.draw(&lines.join("\n"))
    }

    /// `{ code, severity, params, message }`.
    fn alert(&self, alert: &Value) -> String {
        let icon = self.emojis.draw(match alert["severity"].as_str() {
            Some("danger") => ":error:",
            Some("warning") => ":warning:",
            Some("success") => ":success:",
            _ => ":info:",
        });
        let code = alert["code"].as_str().unwrap_or_default();
        if !KNOWN_ALERTS.contains(&code) {
            let message = alert["message"].as_str().unwrap_or_default();
            return format!("{icon} {message}");
        }
        let names = ["count", "left", "joined", "pct"];
        let values = names.map(|name| number_in(&alert["params"][name]));
        let values: Vec<(&str, &str)> = names
            .into_iter()
            .zip(values.iter().map(String::as_str))
            .collect();
        let text = said_with(self.call.lang, &format!("c1_pulse_alert_{code}"), &values);
        format!("{icon} {text}")
    }
}

/// The number written in `value`, whatever its type; `0` when there is none.
fn number_in(value: &Value) -> String {
    let written = value.as_str().and_then(|text| text.trim().parse().ok());
    let number: f64 = value.as_f64().or(written).unwrap_or(0.0);
    number.to_string()
}
