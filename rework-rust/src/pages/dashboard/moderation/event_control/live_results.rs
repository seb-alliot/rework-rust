//! What a flag hunt or a seasonal event shows while it is played: who solved each
//! challenge, and the ranking of those who play.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::answer::{Event, Stats};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use tools::{
    figures::measures::CountedTab,
    writing::translated_texts::{date_and_time, text, text_with},
};

/// As `event_results` of `components/events/live_results.html` takes them.
#[derive(Serialize)]
pub struct Results {
    /// None for a seasonal event: it has only its ranking.
    tabs: Vec<CountedTab>,
    /// Its ranking, else its challenges.
    on_players: bool,
    challenges: Vec<Challenge>,
    players: Vec<Player>,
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

#[derive(Serialize)]
struct Player {
    member: ShownMember,
    score: String,
    /// When they last found something.
    last: String,
}

/// What the page knows when it shows the results.
pub struct Shown<'a> {
    pub stats: Option<&'a Stats>,
    pub wants_players: bool,
    pub address: &'a str,
    pub zone: &'a Tz,
    pub files: &'a MemberFiles<'a>,
}

impl Results {
    pub fn of(event: &Event, shown: &Shown) -> Self {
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
        let tabs = if is_seasonal {
            Vec::new()
        } else {
            let count = (people > 0).then(|| people.to_string());
            vec![
                tab("evc_tab_challenges", "flag", "stats", !on_players, None),
                tab(
                    "evc_tab_participants",
                    "users",
                    "participants",
                    on_players,
                    count,
                ),
            ]
        };
        let players = event.participants.iter().filter(|_| on_players);
        let players = players.map(|player| Player {
            member: shown
                .files
                .show(&player.user_id, player.name(), player.avatar()),
            score: score(&event.kind, player.score),
            last: player.last_solve_at.as_ref().map_or_else(
                || text("evc_no_solves_yet"),
                |date| date_and_time(date, shown.zone),
            ),
        });
        Self {
            tabs,
            on_players,
            challenges: shown
                .stats
                .filter(|_| !on_players)
                .map(|stats| Challenge::all(stats, shown.zone))
                .unwrap_or_default(),
            players: players.collect(),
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
