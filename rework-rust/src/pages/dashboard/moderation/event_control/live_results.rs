//! What a quiz, a flag hunt or a seasonal event shows while it is played: how
//! the answers to the question are spread, who solved each challenge, and the
//! ranking of those who play.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::answer::{Event, Given, Question, Stats};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use tools::{
    figures::measures::CountedTab,
    writing::translated_texts::{date_and_time, text, text_with},
};

/// The colours of the options; the right one has its own.
const COLOURS: [&str; 10] = [
    "#6366f1", "#ec4899", "#06b6d4", "#f59e0b", "#8b5cf6", "#f97316", "#84cc16", "#14b8a6",
    "#3b82f6", "#d946ef",
];
const RIGHT_COLOUR: &str = "#10b981";
/// The length of the ring, for a radius of 40.
const RING: f64 = 251.2;

/// As `event_results` of `components/events/live_results.html` takes them.
#[derive(Serialize)]
pub struct Results {
    /// None for a seasonal event: it has only its ranking.
    tabs: Vec<CountedTab>,
    /// `challenges`, `chart` or `players`.
    shown: &'static str,
    challenges: Vec<Challenge>,
    chart: Option<Chart>,
    players: Vec<Player>,
    last_heading: String,
}

#[derive(Serialize)]
struct Challenge {
    title: String,
    reward: String,
    solved: String,
    solves: Vec<Solve>,
}

#[derive(Serialize)]
struct Solve {
    name: String,
    time: String,
}

/// The answers to the question that is asked.
#[derive(Serialize)]
struct Chart {
    question: String,
    total: String,
    options: Vec<Slice>,
}

#[derive(Serialize)]
struct Slice {
    label: String,
    is_right: bool,
    colour: &'static str,
    count: i64,
    detail: String,
    percent: i64,
    /// Its part of the ring: the length drawn, then where it starts.
    dashes: String,
    offset: String,
}

#[derive(Serialize)]
struct Player {
    member: ShownMember,
    score: String,
    /// What they last did, as a text or as their last answer.
    last: String,
    answer: Option<Answered>,
}

#[derive(Serialize)]
struct Answered {
    label: String,
    is_right: bool,
}

/// What the page knows when it shows the results.
pub struct Shown<'a> {
    pub stats: Option<&'a Stats>,
    /// The question the statistics are about.
    pub question: Option<&'a Question>,
    pub wants_players: bool,
    pub address: &'a str,
    pub zone: &'a Tz,
    pub files: &'a MemberFiles<'a>,
}

fn option_label(question: Option<&Question>, index: i64) -> String {
    question
        .and_then(|question| question.option(index))
        .map_or_else(|| format!("Option {}", index + 1), str::to_string)
}

impl Results {
    pub fn of(event: &Event, shown: &Shown) -> Self {
        let is_hunt = event.kind == "CTF";
        let is_seasonal = event.is_seasonal();
        let on_players = is_seasonal || shown.wants_players;
        let people = event.participants.len();
        let tab = |label: &str, icon, tab: &str, active, count| CountedTab {
            label: text(label),
            icon,
            href: format!("{}?tab={tab}", shown.address),
            active,
            count,
        };
        let first = if is_hunt {
            tab("evc_tab_challenges", "flag", "stats", !on_players, None)
        } else {
            tab("evc_tab_chart", "pie-chart", "stats", !on_players, None)
        };
        let count = (people > 0).then(|| people.to_string());
        let players = tab(
            "evc_tab_participants",
            "users",
            "participants",
            on_players,
            count,
        );
        Self {
            tabs: if is_seasonal {
                Vec::new()
            } else {
                vec![first, players]
            },
            shown: match (on_players, is_hunt) {
                (true, _) => "players",
                (false, true) => "challenges",
                (false, false) => "chart",
            },
            challenges: shown
                .stats
                .filter(|_| is_hunt && !on_players)
                .map(|stats| Challenge::all(stats, shown.zone))
                .unwrap_or_default(),
            chart: shown
                .stats
                .filter(|_| !is_hunt && !on_players)
                .map(|stats| Chart::of(stats, shown.question)),
            players: if on_players {
                event
                    .participants
                    .iter()
                    .map(|player| {
                        let (last, answer) = if is_hunt || is_seasonal {
                            let last = player.last_solve_at.as_ref().map_or_else(
                                || text("evc_no_solves_yet"),
                                |date| date_and_time(date, shown.zone),
                            );
                            (last, None)
                        } else {
                            match last_answer(shown, &player.user_id) {
                                Some(answer) => (String::new(), Some(answer)),
                                None => (text("evc_no_response_yet"), None),
                            }
                        };
                        Player {
                            member: shown.files.show(
                                &player.user_id,
                                player.name(),
                                player.avatar(),
                            ),
                            score: score(&event.kind, player.score),
                            last,
                            answer,
                        }
                    })
                    .collect()
            } else {
                Vec::new()
            },
            last_heading: text(if is_hunt {
                "evc_col_last_solve"
            } else {
                "evc_col_last_activity"
            }),
        }
    }
}

/// A score in the unit of the event.
fn score(kind: &str, score: i64) -> String {
    let name = match kind {
        "ADVENT" => "evc_score_boxes",
        "EGG_HUNT" => "evc_score_eggs",
        _ => "evc_score_points",
    };
    text_with(name, &[("count", &score.to_string())])
}

/// The last answer of a player, to any question, else to the one shown.
fn last_answer(shown: &Shown, user_id: &str) -> Option<Answered> {
    let stats = shown.stats?;
    let is_theirs = |given: &&Given| given.user_id == user_id;
    let given = stats
        .latest_responses
        .iter()
        .find(is_theirs)
        .or_else(|| stats.responses.iter().find(is_theirs))?;
    let label = given
        .option_label
        .clone()
        .filter(|label| !label.is_empty())
        .unwrap_or_else(|| option_label(shown.question, given.option_index));
    Some(Answered {
        label,
        is_right: given.is_correct,
    })
}

impl Challenge {
    fn all(stats: &Stats, zone: &Tz) -> Vec<Self> {
        stats
            .challenges
            .iter()
            .map(|challenge| Self {
                title: challenge.title.clone(),
                reward: format!("{} pts · {} XP", challenge.points, challenge.xp_reward),
                solved: text_with(
                    "evc_solves_count",
                    &[("count", &challenge.solve_count.to_string())],
                ),
                solves: challenge
                    .solves
                    .iter()
                    .map(|solve| Solve {
                        name: solve.username.clone(),
                        time: solve.solved_at.as_ref().map_or_else(String::new, |date| {
                            date.with_timezone(zone).format("%H:%M:%S").to_string()
                        }),
                    })
                    .collect(),
            })
            .collect()
    }
}

impl Chart {
    fn of(stats: &Stats, question: Option<&Question>) -> Self {
        let chosen = stats.chosen();
        let given: i64 = chosen.iter().sum();
        let total = given.max(1) as f64;
        let right = question.and_then(|question| question.correct_option_index);
        let mut before = 0;
        let options = chosen
            .iter()
            .enumerate()
            .map(|(place, &count)| {
                let index = place as i64;
                let is_right = right == Some(index);
                let part = count as f64 / total * 100.0;
                let percent = part.round() as i64;
                let offset = before as f64 / total * 100.0 * 2.51;
                before += count;
                Slice {
                    label: option_label(question, index),
                    is_right,
                    colour: if is_right {
                        RIGHT_COLOUR
                    } else {
                        COLOURS[place % COLOURS.len()]
                    },
                    count,
                    detail: format!("{count} ({percent} %)"),
                    percent,
                    dashes: format!("{} {RING}", part * 2.51),
                    offset: format!("-{offset}"),
                }
            })
            .collect();
        Self {
            question: stats.question_text.clone().unwrap_or_default(),
            total: given.to_string(),
            options,
        }
    }
}
