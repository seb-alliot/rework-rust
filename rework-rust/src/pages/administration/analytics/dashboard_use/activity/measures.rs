//! The figures and their curves.
use super::{
    MINUTES_PER_HOUR, Picked,
    bot_answers::{Day, Fleet},
};
use crate::{
    layout::figures::{NOTHING, compact, voice},
    servers::server_sheet::overview::{
        BLUE, Drawn, GREEN, ORANGE, YELLOW, signed_or_zero, whole_number_text,
    },
};
use pages_core::dashboard::shared::{
    figures::{charts::Layer, measures::MetricTab},
    writing::translated_texts::{counted, number, short_day, text, text_with},
};

/// The figures over the curves, a dash in each when the bot didn't answer.
pub(super) fn metrics(fleet: Option<&Fleet>, picked: Picked) -> Vec<MetricTab> {
    let series = fleet.map_or(&[] as &[Day], |fleet| fleet.series.as_slice());
    let metric = |curve: &'static str,
                  label: &str,
                  color: &'static str,
                  of: fn(&Day) -> f64,
                  value: Option<String>,
                  hint: Option<String>| {
        let recent: Vec<f64> = series.iter().map(of).collect();
        let value = value.unwrap_or_else(|| NOTHING.to_string());
        MetricTab {
            hint,
            href: Picked { curve, ..picked }.link(),
            active: curve == picked.curve,
            ..MetricTab::new(text(label), value, &recent, color)
        }
    };
    let totals = fleet.map(|fleet| &fleet.totals);
    let active: f64 = series.iter().map(|day| day.active_guilds).sum();
    let active = (active / series.len().max(1) as f64).round() as i64;
    vec![
        metric(
            "messages",
            "cns_messages",
            BLUE,
            |day| day.messages_count,
            totals.map(|totals| compact(totals.messages_count)),
            totals.map(|totals| {
                let count = compact(totals.reactions_count);
                text_with("cns_act_reactions", &[("n", &count)])
            }),
        ),
        metric(
            "activeGuilds",
            "cns_act_servers_by_day",
            ORANGE,
            |day| day.active_guilds,
            fleet.map(|_| number(active)),
            fleet.map(|fleet| {
                // `0 serveur`, as `1 serveur` in French.
                match fleet.silent_guilds {
                    0 => text("cns_act_silent_none"),
                    count => counted(count, "cns_act_silent_one", "cns_act_silent_many"),
                }
            }),
        ),
        metric(
            "voice",
            "cns_voice",
            GREEN,
            |day| (day.voice_minutes / MINUTES_PER_HOUR).round(),
            totals.map(|totals| voice(totals.voice_minutes)),
            None,
        ),
        metric(
            "net",
            "cns_net_members",
            YELLOW,
            |day| day.members_joined - day.members_left,
            totals.map(|totals| signed_or_zero(totals.members_joined - totals.members_left)),
            totals.map(|totals| {
                text_with(
                    "cns_net_hint",
                    &[
                        ("joined", &number(totals.members_joined)),
                        ("left", &number(totals.members_left)),
                    ],
                )
            }),
        ),
    ]
}

/// The curve in each of its drawings; none without two days to draw.
pub(super) fn drawn(curve: &str, series: &[Day], picked: &str) -> Vec<Drawn> {
    if series.len() < 2 {
        return Vec::new();
    }
    let layer = |label: &str, color: &'static str, of: fn(&Day) -> f64| Layer {
        label: text(label),
        color,
        values: series.iter().map(of).collect(),
    };
    let layers = || match curve {
        "messages" => vec![
            layer("cns_messages", BLUE, |day| day.messages_count),
            layer("an_adv_row_reactions", ORANGE, |day| day.reactions_count),
        ],
        "activeGuilds" => vec![layer("cns_act_servers", ORANGE, |day| day.active_guilds)],
        "voice" => vec![layer("cns_act_voice_hours", GREEN, |day| {
            (day.voice_minutes / MINUTES_PER_HOUR * 10.0).round() / 10.0
        })],
        _ => vec![
            layer("cns_arrivals", GREEN, |day| day.members_joined),
            layer("cns_departures", YELLOW, |day| day.members_left),
        ],
    };
    let hours = |value: f64| text_with("anx_unit_hours", &[("count", &whole_number_text(value))]);
    let written: &dyn Fn(f64) -> String = if curve == "voice" {
        &hours
    } else {
        &whole_number_text
    };
    let names: Vec<String> = series.iter().map(|day| short_day(&day.date_key)).collect();
    Drawn::each(&names, layers, written, picked)
}
