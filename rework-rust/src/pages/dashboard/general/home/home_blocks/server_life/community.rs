//! The blocks about the members: levels, invitations, economy, events, polls, boosts and climate.
use super::{Around, count, listed, sections::Sections, share, text_with_count};
use crate::{
    cards::{Card, Curve, Empty, Line, Said, Stat, first_lines, or_dash},
    layout::Item,
};
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::{
        local_dates::DatedText,
        translated_texts::{signed, text},
    },
};

/// Above it a score is good, above the next one it is to watch.
pub(super) const GOOD_SCORE: i64 = 70;

pub(super) const FAIR_SCORE: i64 = 40;

impl Sections {
    pub(super) fn leveling(&self, around: &Around<'_>) -> Card {
        let leveling = self.leveling.as_ref();
        let average = leveling.and_then(|leveling| leveling.average_level);
        Card {
            link: around.link("/leveling", "home_leaderboard"),
            figures: vec![
                Stat::new(
                    "home_avg_level",
                    or_dash(average.map(|level| level.to_string())),
                ),
                Stat::new(
                    "home_active_7d",
                    count(leveling.map(|leveling| leveling.active_members)),
                ),
            ],
            notes: vec![Said::new(
                match leveling {
                    None => text("home_leveling_hint"),
                    Some(leveling) if !leveling.enabled => text("home_leveling_disabled"),
                    Some(leveling) => {
                        text_with_count("home_leveling_ranked", leveling.ranked_members)
                    }
                },
                "",
            )],
            ..Card::default()
        }
    }

    pub(super) fn invites(&self, around: &Around<'_>) -> Card {
        let invites = self.invites.as_ref();
        Card {
            link: around.link("/invitations", "home_details"),
            figures: vec![
                Stat::new(
                    "home_active_invites",
                    count(invites.map(|invites| invites.active_codes)),
                ),
                Stat::new(
                    "home_retention",
                    share(invites.and_then(|invites| invites.retention_percent)),
                )
                .toned("success"),
            ],
            notes: vec![Said::new(
                invites.map_or_else(
                    || text("home_invites_hint"),
                    |invites| text_with_count("home_invites_joined", invites.joined_recently),
                ),
                "",
            )],
            ..Card::default()
        }
    }

    pub(super) fn economy(&self, around: &Around<'_>) -> Card {
        let economy = self.economy.as_ref();
        Card {
            link: around.link("/economy", "home_manage"),
            figures: vec![
                Stat::new(
                    "home_in_circulation",
                    count(economy.map(|economy| economy.total_balance.round() as i64)),
                ),
                Stat::new(
                    "home_active_7d",
                    count(economy.map(|economy| economy.active_players)),
                ),
            ],
            notes: vec![Said::new(
                match economy {
                    None => text("home_economy_hint"),
                    Some(economy) if !economy.enabled => text("home_economy_disabled"),
                    Some(economy) => text_with_count("home_economy_players", economy.players),
                },
                "",
            )],
            ..Card::default()
        }
    }

    pub(super) fn events(&self, item: &Item, around: &Around<'_>) -> Card {
        let events = self.events.as_ref();
        let upcoming = events
            .map(|events| events.upcoming.as_slice())
            .unwrap_or_default();
        let lines = upcoming.iter().map(|event| {
            let is_ongoing = event.status == "ONGOING";
            Line {
                href: Some(link_to(around.guild_id, "/events")),
                title: event.title.clone(),
                detail: event.starts_at.is_none().then(|| event.kind.clone()),
                date: event
                    .starts_at
                    .as_ref()
                    .map(|date| DatedText::alone(around.moment(date))),
                badge: Some(if is_ongoing {
                    Said::new(text("ev_status_ongoing"), "success")
                } else {
                    Said::new(text("ev_status_published"), "neutral")
                }),
                ..Line::default()
            }
        });
        let lines = first_lines(lines, if item.row_span >= 2 { 5 } else { 3 }, 3);
        Card {
            link: around.link("/events", "home_see_everything"),
            empty: if lines.is_empty() {
                Empty::new(
                    "home_no_upcoming_events",
                    Some("home_create_event_hint"),
                    "",
                )
            } else {
                None
            },
            parts: listed(lines),
            ..Card::default()
        }
    }

    pub(super) fn polls(&self, item: &Item, around: &Around<'_>) -> Card {
        let polls = self.polls.as_ref();
        let open = polls.map(|polls| polls.open.as_slice()).unwrap_or_default();
        let lines = open.iter().map(|poll| Line {
            title: poll.title.clone(),
            detail: Some(text_with_count("home_poll_votes", poll.vote_count)),
            date: poll
                .closes_at
                .as_ref()
                .map(|date| DatedText::of("home_poll_closes", around.moment(date))),
            ..Line::default()
        });
        let lines = first_lines(lines, if item.row_span >= 2 { 5 } else { 3 }, 3);
        Card {
            link: around.link("/staff-management/polls", "home_see_everything"),
            empty: if lines.is_empty() {
                Empty::new("home_no_active_polls", Some("home_polls_hint"), "")
            } else {
                None
            },
            parts: listed(lines),
            ..Card::default()
        }
    }

    pub(super) fn boosts(&self, around: &Around<'_>) -> Card {
        let boosts = self.boosts.as_ref();
        let card = Card {
            link: around.link("/analytics", "home_details"),
            ..Card::default()
        };
        if boosts.is_some_and(|boosts| !boosts.has_data) {
            return Card {
                notes: vec![Said::new(text("home_boosts_no_data"), "")],
                ..card
            };
        }
        let tier = boosts.and_then(|boosts| boosts.tier);
        let delta = boosts.and_then(|boosts| boosts.delta).unwrap_or_default();
        let counts = [
            ("home_boosts_count", boosts.and_then(|b| b.boost_count)),
            ("home_boosts_boosters", boosts.and_then(|b| b.booster_count)),
        ];
        let counts: Vec<String> = counts
            .into_iter()
            .filter_map(|(name, count)| Some(text_with_count(name, count?)))
            .collect();
        let mut notes = vec![Said::new(
            or_dash((!counts.is_empty()).then(|| counts.join(" · "))),
            "strong",
        )];
        notes.extend(boosts.map(|boosts| match boosts.lost_recently {
            0 => Said::new(text("home_boosts_none_lost"), ""),
            lost => Said::new(text_with_count("home_boosts_lost", lost), "warning"),
        }));
        Card {
            figures: vec![Stat {
                value: or_dash(tier.map(|tier| text_with_count("home_boosts_level", tier))),
                change: moved(delta, format!(" · {}", text("home_boosts_delta"))),
                ..Stat::default()
            }],
            notes,
            ..card
        }
    }

    pub(super) fn climate(&self, around: &Around<'_>) -> Card {
        let climate = self.climate.as_ref();
        let card = Card {
            link: around.link("/analytics", "home_details"),
            curve: climate.and_then(|climate| Curve::of(&climate.history, "var(--series-2)")),
            ..Card::default()
        };
        if climate.is_some_and(|climate| !climate.enabled && climate.analyzed == 0) {
            return Card {
                notes: vec![Said::new(text("home_climate_disabled"), "")],
                ..card
            };
        }
        Card {
            figures: vec![Stat::new(
                "home_climate_toxic",
                share(climate.and_then(|climate| climate.toxic_percent)),
            )],
            notes: climate
                .map(|climate| {
                    let emotion = match climate.dominant_emotion.as_deref() {
                        Some("joy") => text("home_climate_emotion_joy"),
                        Some("sad") => text("home_climate_emotion_sad"),
                        Some("anger") => text("home_climate_emotion_anger"),
                        Some("fear") => text("home_climate_emotion_fear"),
                        _ => or_dash(None),
                    };
                    let analyzed = text_with_count("home_climate_analyzed", climate.analyzed);
                    let title = text("home_climate_emotion");
                    Said::new(format!("{title} : {emotion} · {analyzed}"), "")
                })
                .into_iter()
                .collect(),
            ..card
        }
    }
}

/// `+3`, then `after`; nothing when it didn't move.
pub(super) fn moved(delta: i64, after: String) -> Option<Said> {
    let tone = if delta > 0 { "success" } else { "danger" };
    (delta != 0).then(|| Said::new(format!("{}{after}", signed(delta)), tone))
}
