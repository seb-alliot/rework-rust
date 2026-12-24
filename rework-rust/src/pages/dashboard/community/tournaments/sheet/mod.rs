//! The sheet of a tournament: what it is, what can be done with it, then its
//! board, its matches, its entrants and its results.
mod actions;
mod board_tab;
mod standings;

use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked, Tab,
    answer::{Detail, History, PhaseView, Status, Tournament},
    entrants::EntrantsTab,
    hand_layout::HandLayout,
    labels::{phase_name, phase_summary, status_of, text_of, vote_duration},
    list::interested_text,
    match_form::MatchForm,
    phase_board::Painter,
    public_address,
    results::{HistoryRows, PlayTab},
};
use actions::{MenuItem, StartForm};
use base::common::web::response::Failure;
use guild_tournaments::history;
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, read_answer},
    figures::measures::PageTab,
    forms::form_choices::Choice,
    page::member_visit::Visit,
    writing::translated_texts::{text, text_with},
};
use standings::Champion;

pub use actions::{Write, copy_of};
pub use board_tab::{BoardTab, has_no_draw, next_reading};
pub use standings::{Standings, standings};

/// The form its buttons send: `components/tournaments/sheet.html`.
const DEEDS_FORM: &str = "tournament-deeds";

/// The entries recalled under the matches to play.
const RECENT: usize = 3;

/// What a sheet is made of.
pub struct Known<'a> {
    pub detail: &'a Detail,
    pub interested: Option<i64>,
    pub channels: &'a [Choice],
    pub may_manage: bool,
    pub address: &'a str,
    pub guild_id: &'a str,
    pub zone: Tz,
}

/// As `components/tournaments/sheet.html` takes it.
#[derive(Serialize)]
pub struct Sheet {
    /// Where its forms go.
    sends: String,
    /// This tab, without any dialog.
    here: String,
    title: String,
    status: String,
    tone: &'static str,
    description: String,
    /// Its phases, its votes, its teams.
    lines: Vec<String>,
    interested: Option<String>,
    public_page: Option<String>,
    publish: Option<Write>,
    start: Option<StartForm>,
    menu_label: String,
    menu: Vec<MenuItem>,
    champion: Option<Champion>,
    tabs: Vec<PageTab>,
    shown: Shown,
    match_form: Option<MatchForm>,
    hand_layout: Option<HandLayout>,
    /// During a draw: in how long it is read again, in milliseconds.
    follows: Option<i64>,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "content", rename_all = "lowercase")]
enum Shown {
    Board(Box<BoardTab>),
    Play(Box<PlayTab>),
    Entrants(Box<EntrantsTab>),
    Standings(Standings),
    /// `None` when it can't be read.
    History(Option<HistoryRows>),
}

impl Known<'_> {
    fn tournament(&self) -> &Tournament {
        &self.detail.tournament
    }

    /// Where what changes this tournament is sent.
    fn sends(&self) -> String {
        format!("{}/{}", self.address, self.tournament().id)
    }

    fn tab_address(&self, tab: Tab) -> String {
        format!(
            "{}?t={}&tab={}",
            self.address,
            self.tournament().id,
            tab.id()
        )
    }

    pub async fn sheet(self, asked: &Asked, visit: &Visit) -> Sheet {
        let Self {
            detail, may_manage, ..
        } = self;
        let tournament = self.tournament();
        let status = tournament.status;
        let has_started = status.has_started();
        let is_drawing = detail.draw.is_some();
        let may_score = may_manage && has_started && !is_drawing;

        let tabs = self.tabs();
        let tab = if tabs.contains(&asked.tab) {
            asked.tab
        } else {
            Tab::Board
        };
        let phases = &detail.board.phases;
        let phase = Some(asked.phase)
            .filter(|index| *index < phases.len())
            .unwrap_or(0);
        // What the dialogs come back to.
        let here = match tab {
            Tab::Board => format!("{}&phase={phase}", self.tab_address(tab)),
            tab => self.tab_address(tab),
        };
        let painter = Painter::new(
            &detail.entrants,
            self.zone,
            may_score.then(|| format!("{here}&match=")),
        );
        let may_layout = may_manage
            && !status.is_over()
            && !is_drawing
            && phases.get(phase).is_some_and(|view| view.known);
        let history = if may_manage && matches!(tab, Tab::History | Tab::Play) {
            read_answer::<History>(async {
                let id = path_with("tournament_id", &tournament.id)?;
                let history = history::read(visit.engine(), visit.member.clone(), id);
                Ok::<_, Failure>(history.await)
            })
            .await
        } else {
            None
        };
        let history = history
            .map(|history| HistoryRows::of(history, &detail.entrants, &self.sends(), self.zone));

        let (status_text, tone) = status_of(status);
        let (publish, start) = self.first_actions();
        Sheet {
            sends: self.sends(),
            title: tournament.title.clone(),
            status: status_text,
            tone,
            description: tournament.description.clone(),
            lines: self.lines(),
            interested: self.interested.map(interested_text),
            public_page: (status != Status::Draft)
                .then(|| public_address(self.guild_id, &tournament.id)),
            menu_label: text_with("trn_menu_label", &[("title", &tournament.title)]),
            menu: self.menu(start.as_ref()),
            publish,
            start,
            champion: detail.board.champion.as_ref().map(|champion| Champion {
                name: text_with("trn_champion", &[("name", &champion.name)]),
                avatar_url: painter.avatar(&champion.id),
            }),
            tabs: tabs.iter().map(|open| self.tab(*open, tab)).collect(),
            shown: match tab {
                Tab::Board => {
                    let layout_href = may_layout.then(|| format!("{here}&layout=1"));
                    Shown::Board(Box::new(self.board(phase, layout_href, &painter)))
                }
                Tab::Play => Shown::Play(Box::new(PlayTab::of(
                    &detail.board,
                    &painter,
                    may_score.then(|| self.sends()),
                    may_manage.then(|| history.map(|history| history.recent(RECENT))),
                ))),
                Tab::Entrants => {
                    Shown::Entrants(Box::new(EntrantsTab::of(detail, &self.sends(), may_manage)))
                }
                Tab::Standings => Shown::Standings(standings(&detail.board, &painter)),
                Tab::History => Shown::History(history),
            },
            match_form: asked
                .played
                .as_deref()
                .filter(|_| may_score)
                .and_then(|key| {
                    let mut matches = phases.iter().flat_map(PhaseView::matches);
                    let played = matches.find(|played| played.key() == key)?;
                    MatchForm::of(played, &painter, &self.sends(), &here)
                }),
            hand_layout: (may_layout && tab == Tab::Board && asked.layout.is_some())
                .then(|| HandLayout::of(tournament, phase, &phases[phase], &self.sends(), &here)),
            follows: detail.draw.as_ref().map(next_reading),
            here,
        }
    }

    fn lines(&self) -> Vec<String> {
        let tournament = self.tournament();
        let phases: Vec<_> = tournament
            .phases
            .iter()
            .enumerate()
            .map(|(index, phase)| {
                format!(
                    "{}: {}",
                    phase_name(&phase.name, index),
                    phase_summary(phase)
                )
            })
            .collect();
        let mut lines = vec![phases.join(" → ")];
        if tournament.vote_minutes > 0 {
            let duration = vote_duration(tournament.vote_minutes);
            lines.push(text_with("trn_votes_line", &[("duration", &duration)]));
        }
        if tournament.team_size > 1 {
            lines.push(text_of("trn_teams_line", &[("size", tournament.team_size)]));
        }
        if tournament.status == Status::Draft && self.may_manage && tournament.channel_id.is_none()
        {
            lines.push(text("trn_publish_needs_channel"));
        }
        lines
    }

    fn tabs(&self) -> Vec<Tab> {
        let status = self.tournament().status;
        let is_drawing = self.detail.draw.is_some();
        let mut tabs = vec![Tab::Board];
        if status == Status::Running && !is_drawing {
            tabs.push(Tab::Play);
        }
        tabs.push(Tab::Entrants);
        if status.has_started() && !is_drawing {
            tabs.push(Tab::Standings);
        }
        if status.has_started() && self.may_manage {
            tabs.push(Tab::History);
        }
        tabs
    }

    fn tab(&self, tab: Tab, opened: Tab) -> PageTab {
        let (name, icon, count) = match tab {
            Tab::Board => ("trn_tab_board", "git-branch", 0),
            Tab::Play => (
                "trn_tab_play",
                "list-checks",
                self.detail.board.agenda().len(),
            ),
            Tab::Entrants => ("trn_tab_entrants", "users", self.detail.entrants.len()),
            Tab::Standings => ("trn_tab_standings", "trophy", 0),
            Tab::History => ("trn_tab_history", "history", 0),
        };
        PageTab {
            label: match count {
                0 => text(name),
                count => format!("{} ({count})", text(name)),
            },
            icon,
            href: self.tab_address(tab),
            active: tab == opened,
        }
    }
}
