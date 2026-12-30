//! What a rule that is met tells, in its channel and to the members it names.
use runique::{prelude::*, translation::Lang};

use super::{
    readings::Reading,
    rules::{Metric, Watched, Window},
};
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Embed, Mentions, Message},
    server_content::server::{self, Server},
};
use base_writing::format::{grouped_number, iso_date};
use discord_shared::language::{said, said_with};
use entities_measures::analytics_alert_rule::Model;
use guild_core::language::spoken_on;

const COLOR: u32 = 0xE8_A3_3D;
const MOST_MEMBERS_TOLD: usize = 10;

/// Whether anyone got it.
pub async fn send(db: &ADb, rule: &Model, watched: Watched, reading: &Reading) -> bool {
    let guild_id = rule.guild_id.as_str();
    let server = match server::server(guild_id).await {
        Ok(server) => server,
        Err(error) => {
            tracing::warn!(%error, guild_id, "alerte non envoyée, serveur illisible");
            return false;
        }
    };
    let Some(server) = (*server).as_ref() else {
        return false;
    };
    let lang = spoken_on(db, guild_id).await;
    let warning = written(lang, server, rule, watched, reading);
    let silent = || Message::embed(warning.clone()).notifying(Mentions::Closed);
    let mut is_told = false;

    let channel = rule.notify_channel_id.as_deref();
    if let Some(channel) = channel.filter(|id| server.channel(id).is_some()) {
        match messages::post(channel, &silent()).await {
            Ok(_) => is_told = true,
            Err(error) => tracing::warn!(%error, channel, "salon d'alerte injoignable"),
        }
    }
    let origin = said_with(lang, "y3_patch_sent_from", &[("server", &server.name)]);
    let members = rule.notify_user_ids.as_deref().unwrap_or_default();
    for user_id in members.iter().take(MOST_MEMBERS_TOLD) {
        // Only who is still on the server reads its figures.
        let is_there = server::ask_member(guild_id, user_id).await;
        if matches!(is_there, Ok(Some(_))) {
            // Closed private messages aren't a failure of the alert.
            is_told |= messages::tell(user_id, silent(), &origin).await.is_ok();
        }
    }
    is_told
}

fn written(
    lang: Lang,
    server: &Server,
    rule: &Model,
    watched: Watched,
    reading: &Reading,
) -> Embed {
    Embed {
        title: said_with(lang, "anr_alert_title", &[("name", &rule.name)]),
        description: Some(described(lang, rule, watched, reading)),
        color: COLOR,
        footer: Some(said_with(
            lang,
            "anr_alert_footer",
            &[("guild", &server.name)],
        )),
        timestamp: iso_date(&now()),
        ..Embed::default()
    }
}

/// The figure, then what it is compared to.
fn described(lang: Lang, rule: &Model, watched: Watched, reading: &Reading) -> String {
    let unit = match watched.metric {
        Metric::UnansweredRate => " %",
        Metric::PulseScore => "/100",
        _ => "",
    };
    let with_unit = |value: f64| format!("{}{unit}", number(value, lang));
    let figure = said_with(
        lang,
        "anr_alert_value",
        &[
            ("metric", &said(lang, name_of(watched.metric))),
            ("period", &said(lang, period_of(watched.window))),
            ("value", &with_unit(reading.value)),
        ],
    );
    let compared = if matches!(rule.condition.as_str(), "drop_pct" | "rise_pct") {
        let usual = reading.baseline.unwrap_or(0.0);
        let change = if usual > 0.0 {
            (reading.value - usual) / usual * 100.0
        } else {
            0.0
        };
        let sign = if change > 0.0 { "+" } else { "" };
        let change = format!("{sign}{} %", number(change, lang));
        said_with(
            lang,
            "anr_alert_versus",
            &[("change", &change), ("baseline", &with_unit(usual))],
        )
    } else {
        let side = if rule.condition == "above" { ">" } else { "<" };
        said_with(
            lang,
            "anr_alert_threshold",
            &[("op", side), ("threshold", &with_unit(rule.threshold))],
        )
    };
    format!("{figure}\n{compared}")
}

fn name_of(metric: Metric) -> &'static str {
    match metric {
        Metric::Messages => "anr_metric_messages",
        Metric::VoiceMinutes => "anr_metric_voice",
        Metric::ActiveMembers => "anr_metric_active",
        Metric::Joins => "anr_metric_joins",
        Metric::Leaves => "anr_metric_leaves",
        Metric::NetJoins => "anr_metric_net_joins",
        Metric::Sanctions => "anr_metric_sanctions",
        Metric::ChannelRate => "anr_metric_channel_rate",
        Metric::UnansweredRate => "anr_metric_unanswered",
        Metric::PulseScore => "anr_metric_pulse_score",
    }
}

fn period_of(window: Window) -> &'static str {
    match window {
        Window::Hour => "anr_period_hour",
        Window::Day => "anr_period_day",
        Window::Week => "anr_period_week",
    }
}

/// One digit after the point at most, as the language writes it.
fn number(value: f64, lang: Lang) -> String {
    let lang = lang.code();
    // Halves go up, below zero too, as in JavaScript.
    let tenths = (value * 10.0 + 0.5).floor() as i64;
    let sign = if tenths < 0 { "-" } else { "" };
    let whole = grouped_number(tenths.abs() / 10, lang);
    match tenths.abs() % 10 {
        0 => format!("{sign}{whole}"),
        digit => {
            let point = if lang == "fr" { ',' } else { '.' };
            format!("{sign}{whole}{point}{digit}")
        }
    }
}
