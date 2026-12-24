//! The figures that count.
use runique::prelude::*;

use super::{DAYS_OF_A_WEEK, FREE_PLAN};
use crate::{
    layout::figures::{NOTHING, Tile},
    overview::{
        answers::{Answers, Billing, Sample, Stats},
        todo::{SLOW_PING, is_memory_full},
    },
};
use pages_core::dashboard::shared::{
    figures::charts,
    writing::translated_texts::{counted, number, text, text_with},
};

pub(super) fn tiles(answers: &Answers) -> Vec<Tile> {
    let stats = answers.stats.as_ref();
    let billing = answers.billing.as_ref();
    let samples = answers
        .health
        .as_ref()
        .map_or(&[] as &[Sample], |health| health.samples.as_slice());
    let recent =
        |of: fn(&Sample) -> f64| charts::spark(&samples.iter().map(of).collect::<Vec<_>>());
    let or_nothing = |value: Option<String>| value.unwrap_or_else(|| NOTHING.to_string());

    let since = Utc::now() - chrono::TimeDelta::days(DAYS_OF_A_WEEK);
    let new = answers
        .servers
        .iter()
        .flatten()
        .filter(|server| server.joined_at.is_some_and(|joined| joined > since))
        .count();
    let new_hint = if new > 0 {
        text_with("cns_tile_servers_hint", &[("n", &number(new as i64))])
    } else {
        String::new()
    };
    let average = stats
        .filter(|stats| stats.guild_count > 0)
        .map(|stats| (stats.user_count as f64 / stats.guild_count as f64).round() as i64);
    let health_tone = match stats {
        Some(stats) if stats.shards_off() != 0 || stats.shard_count == 0 => "danger",
        Some(stats) if is_memory_full(stats) => "danger",
        Some(stats) if stats.average_shard_ping > SLOW_PING => "warning",
        _ => "success",
    };
    vec![
        Tile {
            label: text("cns_space_servers"),
            value: or_nothing(stats.map(|stats| number(stats.guild_count))),
            hint: new_hint,
            icon: "server",
            tone: "info",
            spark: recent(|sample| sample.guilds),
            href: "/admin/servers",
        },
        Tile {
            label: text("cns_tile_members"),
            value: or_nothing(stats.map(|stats| number(stats.user_count))),
            hint: average
                .map(|count| text_with("cns_tile_members_hint", &[("n", &number(count))]))
                .unwrap_or_default(),
            icon: "users",
            tone: "primary",
            spark: None,
            href: "",
        },
        Tile {
            label: text("cns_tile_paying"),
            value: or_nothing(billing.map(|billing| number(paying(billing)))),
            hint: billing
                .map(|billing| {
                    let subscriptions = counted(
                        billing.subscriptions,
                        "cns_subscription_one",
                        "cns_subscription_many",
                    );
                    let trials = counted(billing.trials, "cns_trial_one", "cns_trial_many");
                    format!("{subscriptions} · {trials}")
                })
                .unwrap_or_default(),
            icon: "credit-card",
            tone: "success",
            spark: None,
            href: "/admin/billing",
        },
        Tile {
            label: text("cns_tile_health"),
            value: or_nothing(stats.map(|stats| {
                text_with(
                    "cns_milliseconds",
                    &[("n", &number(stats.average_shard_ping))],
                )
            })),
            hint: stats.map(health_hint).unwrap_or_default(),
            icon: "activity",
            tone: health_tone,
            spark: recent(|sample| sample.average_ping),
            href: "/admin/shards",
        },
    ]
}

fn health_hint(stats: &Stats) -> String {
    text_with(
        "cns_tile_health_hint",
        &[
            ("online", &number(stats.online_shard_count)),
            ("count", &number(stats.shard_count)),
            ("memory", &number(stats.memory_percent())),
        ],
    )
}

/// How many servers have a plan that isn't free.
fn paying(billing: &Billing) -> i64 {
    let paid = billing.counts.iter().filter(|(plan, _)| *plan != FREE_PLAN);
    paid.map(|(_, count)| count).sum()
}
