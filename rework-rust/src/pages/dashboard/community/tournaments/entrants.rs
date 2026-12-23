//! Who plays: the staff adds, renames, replaces and orders the entrants before
//! the start; then the list is fixed, but for the names and those who leave.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    answer::{Detail, Player, Registered, Status},
    labels::text_of,
    phase_board::initial_of,
    sheet::Write,
};
use crate::pages::dashboard::shared::translated_texts::{text, text_with};

const LONGEST_NAME: u32 = 64;

/// As `components/tournaments/entrants.html` takes it.
#[derive(Serialize)]
pub struct EntrantsTab {
    adds: Option<Adds>,
    /// Where their order is written, before the start.
    order: Option<String>,
    has_teams: bool,
    /// Something can be changed in a row.
    is_editable: bool,
    entrants: Vec<Row>,
    waiters: Option<Waiters>,
    longest_name: u32,
}

#[derive(Serialize)]
struct Adds {
    writes: String,
    /// One name.
    label: String,
    hint: String,
}

#[derive(Serialize)]
struct Row {
    id: String,
    seed: String,
    name: String,
    avatar_url: String,
    initial: String,
    detail: String,
    is_withdrawn: bool,
    up_label: String,
    down_label: String,
    /// Opens the dialog that names it or replaces it.
    edit: Option<Write>,
    withdraw: Option<Write>,
    remove: Option<Write>,
    team: Option<Team>,
}

#[derive(Serialize)]
struct Team {
    players: Vec<TeamPlayer>,
    /// Opens the dialog that adds one, while there is room.
    add: Option<Write>,
    code: Option<String>,
}

#[derive(Serialize)]
struct TeamPlayer {
    name: String,
    remove: Option<Write>,
}

#[derive(Serialize)]
struct Waiters {
    title: String,
    hint: String,
    members: Vec<Waiter>,
}

#[derive(Serialize)]
struct Waiter {
    name: String,
    admit: Option<Write>,
}

/// What may be done with the entrants.
#[derive(Clone, Copy)]
struct Rights {
    /// Name, replace.
    edits: bool,
    /// Add, remove, order.
    lists: bool,
    /// Say who left.
    withdraws: bool,
}

impl EntrantsTab {
    /// `api`: that of the tournament.
    pub fn of(detail: &Detail, api: &str, may_manage: bool) -> Self {
        let status = detail.tournament.status;
        let team_size = detail.tournament.team_size;
        let rights = Rights {
            edits: may_manage && !status.is_over(),
            lists: may_manage && status.is_open(),
            withdraws: may_manage && status.has_started() && detail.draw.is_none(),
        };
        let has_teams = team_size > 1;
        let api = format!("{api}/entrants");
        Self {
            adds: rights.lists.then(|| {
                let (label, hint) = if has_teams {
                    ("trn_add_team", "trn_add_team_hint")
                } else {
                    ("trn_add_name", "trn_add_name_hint")
                };
                Adds {
                    writes: format!("POST {api}"),
                    label: text(label),
                    hint: text(hint),
                }
            }),
            order: (rights.lists && detail.entrants.len() > 1).then(|| format!("{api}/order")),
            has_teams,
            is_editable: rights.edits || rights.withdraws,
            entrants: detail
                .entrants
                .iter()
                .map(|entrant| Row::of(entrant, team_size, rights, &api))
                .collect(),
            waiters: (!detail.waiters.is_empty())
                .then(|| Waiters::of(&detail.waiters, status, rights, &api)),
            longest_name: LONGEST_NAME,
        }
    }
}

impl Row {
    fn of(entrant: &Registered, team_size: i64, rights: Rights, api: &str) -> Self {
        let name = entrant.name.as_str();
        let named = |text: &str| text_with(text, &[("name", name)]);
        let api = format!("{api}/{}", entrant.id);
        let mut detail = if team_size > 1 {
            text_of(
                "trn_team_players",
                &[("count", entrant.members.len() as i64), ("size", team_size)],
            )
        } else {
            text(if entrant.user_id.is_some() {
                "trn_entrant_member"
            } else {
                "trn_entrant_free"
            })
        };
        if entrant.withdrawn {
            detail = format!("{detail} · {}", text("trn_withdrawn"));
        }
        Self {
            id: entrant.id.clone(),
            seed: match entrant.seed {
                0 => String::new(),
                seed => seed.to_string(),
            },
            name: name.to_owned(),
            avatar_url: entrant.avatar_url.clone().unwrap_or_default(),
            initial: initial_of(name),
            detail,
            is_withdrawn: entrant.withdrawn,
            up_label: named("trn_entrant_up"),
            down_label: named("trn_entrant_down"),
            edit: rights
                .edits
                .then(|| Write::new(named("trn_entrant_edit"), format!("PATCH {api}"))),
            withdraw: rights.withdraws.then(|| {
                let writes = format!("PUT {api}/withdrawn");
                let write = |label: &str| Write {
                    body: format!(r#"{{"withdrawn": {}}}"#, !entrant.withdrawn),
                    ..Write::new(text(label), writes)
                };
                if entrant.withdrawn {
                    write("trn_reinstate")
                } else {
                    write("trn_withdraw")
                        .asking(
                            &named("trn_withdraw_confirm_title"),
                            &text("trn_withdraw_confirm_desc"),
                        )
                        .at_risk()
                }
            }),
            remove: rights.lists.then(|| Write {
                confirm_label: text("trn_entrant_remove"),
                ..Write::new(named("trn_entrant_remove_named"), format!("DELETE {api}")).asking(
                    &text("trn_entrant_remove_title"),
                    &named("trn_entrant_remove_desc"),
                )
            }),
            team: (team_size > 1).then(|| Team {
                players: entrant
                    .members
                    .iter()
                    .map(|player| TeamPlayer {
                        name: player.name.clone(),
                        remove: rights.edits.then(|| {
                            Write::new(
                                text_with(
                                    "trn_team_player_remove",
                                    &[("team", name), ("name", &player.name)],
                                ),
                                format!("DELETE {api}/members/{}", player.user_id),
                            )
                        }),
                    })
                    .collect(),
                add: (rights.edits && (entrant.members.len() as i64) < team_size).then(|| {
                    Write::new(
                        text_with("trn_team_player_add", &[("team", name)]),
                        format!("POST {api}/members"),
                    )
                }),
                code: entrant.team_code.clone().filter(|_| rights.lists),
            }),
        }
    }
}

impl Waiters {
    fn of(waiting: &[Player], status: Status, rights: Rights, api: &str) -> Self {
        Self {
            title: text_of("trn_waiters_heading", &[("count", waiting.len() as i64)]),
            hint: text(if status.is_open() {
                "trn_waiters_hint"
            } else {
                "trn_waiters_hint_started"
            }),
            members: waiting
                .iter()
                .map(|player| Waiter {
                    name: player.name.clone(),
                    admit: rights.lists.then(|| Write {
                        body: json!({ "userId": player.user_id }).to_string(),
                        ..Write::new(
                            text_with("trn_waiter_admit", &[("name", &player.name)]),
                            format!("POST {api}"),
                        )
                    }),
                })
                .collect(),
        }
    }
}
