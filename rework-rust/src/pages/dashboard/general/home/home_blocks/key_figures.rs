//! The server's figures on the home page, and its sanctions of the week.
use runique::prelude::*;

use crate::{
    cards::{Card, CardLink, Line, Part, Said, Stat, first_lines},
    layout::Item,
};
use pages_core::dashboard::shared::writing::translated_texts::{
    counted, number, signed, text, text_with,
};

/// `/analytics`, of which the home page reads the figures of the moment.
#[derive(Deserialize)]
pub struct Analytics {
    live: Option<Live>,
    totals: Option<Moves>,
    moderation: Option<Moderation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Live {
    humans_count: i64,
    bots_count: i64,
    online_members: i64,
    idle_members: i64,
    dnd_members: i64,
    voice_connected: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Moves {
    joins: i64,
    leaves: i64,
    net_growth: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Moderation {
    totals: Sanctions,
    active_sanctions: i64,
    #[serde(default)]
    recent_sanctions: Vec<Sanction>,
}

#[derive(Deserialize)]
struct Sanctions {
    warns: i64,
    timeouts: i64,
    kicks: i64,
    bans: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sanction {
    target_tag: Option<String>,
    #[serde(rename = "type")]
    kind: String,
}

impl Analytics {
    /// The people and the bots of the server.
    pub fn members(&self) -> Option<i64> {
        let live = self.live.as_ref()?;
        Some(live.humans_count + live.bots_count)
    }
}

#[derive(Serialize)]
pub struct Figure {
    label: String,
    icon: &'static str,
    value: String,
    note: String,
    falls: bool,
    /// The page it opens, when the member may see it.
    href: Option<String>,
}

/// `members_page`: where the number of members leads.
pub fn figures(analytics: &Analytics, members_page: Option<String>) -> Vec<Figure> {
    let (Some(live), Some(totals)) = (&analytics.live, &analytics.totals) else {
        return Vec::new();
    };
    let figure = |label, icon, value, note| Figure {
        label: text(label),
        icon,
        value,
        note,
        falls: false,
        href: None,
    };
    let connected = live.online_members + live.idle_members + live.dnd_members;
    vec![
        Figure {
            href: members_page,
            ..figure(
                "home_members_label",
                "user",
                number(live.humans_count),
                counted(live.bots_count, "home_bots_one", "home_bots_count"),
            )
        },
        figure(
            "home_connected_label",
            "wifi",
            number(connected),
            text_with(
                "home_online_available",
                &[("n", &number(live.online_members))],
            ),
        ),
        figure(
            "home_in_voice",
            "mic",
            number(live.voice_connected),
            text("home_right_now"),
        ),
        Figure {
            falls: totals.net_growth < 0,
            ..figure(
                "home_this_week",
                "trending-up",
                signed(totals.net_growth),
                text_with(
                    "home_joins_leaves_note",
                    &[
                        ("joins", &number(totals.joins)),
                        ("leaves", &number(totals.leaves)),
                    ],
                ),
            )
        },
    ]
}

/// The sanctions of the week, the last ones in a higher block.
pub fn sanctions(analytics: Option<&Analytics>, item: &Item, guild_id: &str) -> Card {
    let card = Card {
        icon: "shield",
        link: CardLink::to(guild_id, "/analytics", "home_details"),
        ..Card::default()
    };
    let Some(Moderation {
        totals,
        active_sanctions,
        recent_sanctions,
    }) = analytics.and_then(|analytics| analytics.moderation.as_ref())
    else {
        return Card {
            notes: vec![Said::new(text("home_no_data"), "")],
            ..card
        };
    };
    let figure = |label, icon, value: i64| Stat {
        icon,
        ..Stat::new(label, value.to_string())
    };
    let shown = match item.row_span {
        3.. => 6,
        2 => 3,
        _ => 0,
    };
    let recent = recent_sanctions.iter().map(|sanction| Line {
        title: sanction
            .target_tag
            .clone()
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| text("home_member")),
        aside: Some(sanction.kind.clone()),
        ..Line::default()
    });
    let recent = first_lines(recent, shown, 0);
    Card {
        figures: vec![
            figure("home_mod_warns", "alert-triangle", totals.warns),
            figure("home_mod_timeouts", "clock", totals.timeouts),
            figure("home_mod_kicks", "log-out", totals.kicks),
            figure("home_mod_bans", "gavel", totals.bans),
        ],
        notes: vec![if *active_sanctions > 0 {
            let count = counted(
                *active_sanctions,
                "home_active_sanctions_one",
                "home_active_sanctions",
            );
            Said::new(count, "warning")
        } else {
            Said::new(text("home_mod_week_note"), "")
        }],
        parts: if recent.is_empty() {
            Vec::new()
        } else {
            vec![Part {
                title: Some(text("home_recent_sanctions")),
                lines: recent,
            }]
        },
        ..card
    }
}
