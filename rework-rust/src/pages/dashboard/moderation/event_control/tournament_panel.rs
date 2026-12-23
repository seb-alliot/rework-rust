//! Running a tournament: drawing its tree, giving the score of a match from
//! its board, its ranking and its seeds.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    answer::{Entrant, Tournament},
    tournament_board::Board,
};
use crate::pages::dashboard::shared::translated_texts::{Texts, text, text_with, texts};

/// What the dialog of a match says, filled by `event_control.js`.
const SAID: &[&str] = &[
    "tn_export_failed",
    "tn_link_copied",
    "tn_link_copy_failed",
    "tn_match_subtitle",
    "tn_match_title",
    "tn_max_sets",
    "tn_remove_set",
    "tn_score_hint",
    "tn_set_n",
    "tn_set_score_aria",
    "tn_sets_won",
];

/// As `bracket_panel` of `components/events/tournament_panel.html` takes it.
#[derive(Serialize)]
pub struct Panel {
    summary: String,
    is_seeded: bool,
    /// Two registrations at least.
    may_generate: bool,
    not_generated: String,
    public: String,
    /// The name of the image exported.
    file_name: String,
    board_address: String,
    generates: String,
    more: Vec<Step>,
    tabs: Vec<Tab>,
    /// `board`, `standings`, `seeds`, `registrations`, or `nothing` while the
    /// tree isn't drawn.
    shown: &'static str,
    board: Option<Board>,
    standings: Option<Standings>,
    seeds: Option<Seeds>,
    has_set_detail: bool,
    /// Where the score of a match is written, before its place in the tree.
    matches: String,
    said: Texts,
}

/// As `menu` of `components/actions/menu.html` takes it.
#[derive(Serialize)]
struct Step {
    label: String,
    description: String,
    icon: &'static str,
    writes: String,
    body: String,
    confirms: String,
    confirm_label: String,
    tone: &'static str,
    says: String,
    goes_to: String,
}

#[derive(Serialize)]
struct Tab {
    label: String,
    icon: &'static str,
    href: String,
    active: bool,
    /// Nothing to show before the tree is drawn.
    is_off: bool,
    count: String,
}

#[derive(Serialize)]
pub struct Standings {
    who: String,
    rows: Vec<Standing>,
}

#[derive(Serialize)]
struct Standing {
    /// Empty while they are still playing.
    place: String,
    name: String,
    seed: String,
    members: String,
    wins: i64,
    losses: i64,
    sets: String,
}

#[derive(Serialize)]
struct Seeds {
    is_played: bool,
    swaps: String,
    entrants: Vec<Seeded>,
}

#[derive(Serialize)]
struct Seeded {
    seed: i64,
    name: String,
    /// What its list is for, read out.
    label: String,
    /// `3. Name`, as the other lists offer it.
    choice: String,
    body: String,
}

impl Panel {
    /// `address`: the page's own; `api`: the event's; `public`: the page
    /// anyone follows the tournament on.
    pub fn of(
        tournament: &Tournament,
        asked: Option<&str>,
        address: &str,
        api: &str,
        public: String,
    ) -> Self {
        let settings = &tournament.settings;
        let is_seeded = tournament.seeded;
        let api = format!("{api}/tournament");
        let at = |tab: &str| format!("{address}?tab={tab}");
        let shown = match asked {
            Some("registrations") => "registrations",
            Some("board" | "standings" | "seeds") if !is_seeded => "nothing",
            Some("standings") => "standings",
            Some("seeds") => "seeds",
            Some("board") => "board",
            _ if is_seeded => "board",
            _ => "registrations",
        };
        // The tab asked for stays the one picked, even with nothing in it.
        let picked = match (shown, asked) {
            ("nothing", Some(asked)) => asked,
            _ => shown,
        };
        let tab = |label: &str, icon, id: &str, is_off, count: i64| Tab {
            label: text(label),
            icon,
            href: at(id),
            active: picked == id,
            is_off,
            count: if count > 0 {
                count.to_string()
            } else {
                String::new()
            },
        };

        let format = text(match settings.format.as_str() {
            "DOUBLE" => "tn_format_double",
            "GROUPS" => "tn_format_groups",
            _ => "tn_format_single",
        });
        let mut summary = vec![format, format!("BO{}", settings.best_of)];
        if let Some(best_of) = settings.final_best_of.filter(|best_of| *best_of != 0) {
            summary.push(text_with(
                "tn_final_bo",
                &[("bestOf", &best_of.to_string())],
            ));
        }
        summary.push(if settings.team_size > 1 {
            text_with("tn_teams_of", &[("size", &settings.team_size.to_string())])
        } else {
            text("tn_solo")
        });

        Self {
            summary: summary.join(" · "),
            is_seeded,
            may_generate: tournament.registrations >= 2,
            not_generated: text_with(
                "tn_not_generated_desc",
                &[("count", &tournament.registrations.to_string())],
            ),
            public,
            file_name: tournament.event.title.clone(),
            board_address: at("board"),
            generates: format!("{api}/generate"),
            more: vec![
                Step {
                    label: text("tn_regenerate_random"),
                    description: text("tn_regenerate_desc"),
                    icon: "refresh-cw",
                    writes: format!("POST {api}/generate"),
                    body: json!({ "shuffle": true }).to_string(),
                    confirms: [
                        text("tn_regenerate_confirm_title"),
                        text("tn_regenerate_confirm_desc"),
                    ]
                    .join("\n\n"),
                    confirm_label: text("tn_regenerate_confirm_btn"),
                    tone: "warning",
                    says: text("tn_generated_toast"),
                    goes_to: at("board"),
                },
                Step {
                    label: text("tn_reset"),
                    description: text("tn_reset_desc"),
                    icon: "rotate-ccw",
                    writes: format!("POST {api}/reset"),
                    body: "{}".to_string(),
                    confirms: [
                        text("tn_reset_confirm_title"),
                        text("tn_reset_confirm_desc"),
                    ]
                    .join("\n\n"),
                    confirm_label: text("tn_reset_confirm_btn"),
                    tone: "danger",
                    says: text("tn_reset_toast"),
                    goes_to: at("registrations"),
                },
            ],
            tabs: vec![
                tab("tn_tab_board", "git-branch", "board", !is_seeded, 0),
                tab("tn_tab_standings", "trophy", "standings", !is_seeded, 0),
                tab("tn_tab_seeds", "hash", "seeds", !is_seeded, 0),
                tab(
                    "tn_tab_registrations",
                    "users",
                    "registrations",
                    false,
                    tournament.registrations,
                ),
            ],
            shown,
            board: (shown == "board").then(|| Board::of(tournament)),
            standings: (shown == "standings").then(|| Standings::of(tournament)),
            seeds: (shown == "seeds").then(|| Seeds::of(tournament, &api)),
            has_set_detail: settings.set_detail,
            matches: format!("{api}/matches"),
            said: texts(SAID),
        }
    }
}

impl Standings {
    pub fn of(tournament: &Tournament) -> Self {
        Self {
            who: text(if tournament.settings.team_size > 1 {
                "tn_col_team"
            } else {
                "tn_col_player"
            }),
            rows: tournament
                .standings
                .iter()
                .map(|row| Standing {
                    place: row.placement.map_or_else(String::new, |place| {
                        let medal = match place {
                            1 => "🥇",
                            2 => "🥈",
                            3 => "🥉",
                            _ => "",
                        };
                        let place = text_with("tn_place", &[("n", &place.to_string())]);
                        format!("{medal} {place}").trim().to_string()
                    }),
                    name: row.entrant.name.clone(),
                    seed: format!("#{}", row.entrant.seed),
                    members: row.entrant.members.join(", "),
                    wins: row.wins,
                    losses: row.losses,
                    sets: format!("{} – {}", row.sets_won, row.sets_lost),
                })
                .collect(),
        }
    }
}

impl Seeds {
    fn of(tournament: &Tournament, api: &str) -> Self {
        let mut entrants: Vec<&Entrant> = tournament.entrants.iter().collect();
        entrants.sort_by_key(|entrant| entrant.seed);
        Self {
            is_played: tournament
                .stages
                .iter()
                .flat_map(|stage| stage.rounds.iter().flatten())
                .any(|played| played.is_played()),
            swaps: format!("POST {api}/swap"),
            entrants: entrants
                .into_iter()
                .map(|entrant| Seeded {
                    seed: entrant.seed,
                    name: entrant.name.clone(),
                    label: text_with("tn_swap_with", &[("name", &entrant.name)]),
                    choice: format!("{}. {}", entrant.seed, entrant.name),
                    body: json!({ "seedA": entrant.seed }).to_string(),
                })
                .collect(),
        }
    }
}
