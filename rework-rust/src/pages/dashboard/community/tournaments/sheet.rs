//! The sheet of a tournament: what it is, what can be done with it, then its
//! board, its matches, its entrants and its results.
use chrono::TimeDelta;
use chrono_tz::Tz;
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Asked, Tab,
    answer::{Board, Detail, Draw, History, PhaseView, Status, Tournament},
    entrants::EntrantsTab,
    hand_layout::HandLayout,
    labels::{phase_name, phase_summary, status_of, text_of, vote_duration},
    list::interested_text,
    match_form::MatchForm,
    phase_board::{BoardPicture, Label, Painter},
    public_address,
    results::{HistoryRows, PlayTab},
};
use crate::common::response::Failure;
use crate::guild::tournaments::history;
use crate::pages::dashboard::shared::{
    form_choices::{Choice, channel_name},
    measures::PageTab,
    member_visit::Visit,
    route_answers::{path_with, read_answer},
    translated_texts::{text, text_with},
};

/// The entries recalled under the matches to play.
const RECENT: usize = 3;
/// As the title of a tournament may be.
const LONGEST_TITLE: usize = 100;
/// A draw is read again at each name, within these limits: the bot counts the
/// readings of an address.
const SOONEST_READING: TimeDelta = TimeDelta::seconds(2);
const LATEST_READING: TimeDelta = TimeDelta::seconds(25);
/// The bot may keep an answer for a second.
const READING_MARGIN: TimeDelta = TimeDelta::milliseconds(500);

/// What a sheet is made of.
pub struct Known<'a> {
    pub detail: &'a Detail,
    pub interested: Option<i64>,
    pub channels: &'a [Choice],
    pub may_manage: bool,
    pub address: &'a str,
    pub api: &'a str,
    pub guild_id: &'a str,
    pub zone: Tz,
}

/// As `components/tournaments/sheet.html` takes it.
#[derive(Serialize)]
pub struct Sheet {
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

/// A button that writes: `components/tournaments/write.html`.
#[derive(Serialize)]
pub struct Write {
    pub label: String,
    /// `POST /api/…`.
    pub writes: String,
    /// In JSON.
    pub body: String,
    pub confirms: String,
    /// What the button of the question says, and its tone.
    pub confirm_label: String,
    pub tone: &'static str,
}

impl Write {
    pub fn new(label: String, writes: String) -> Self {
        Self {
            label,
            writes,
            body: "{}".to_owned(),
            confirms: String::new(),
            confirm_label: String::new(),
            tone: "",
        }
    }

    /// `title` and `description`: their texts, already written.
    pub fn asking(self, title: &str, description: &str) -> Self {
        Self {
            confirms: format!("{title}\n\n{description}"),
            confirm_label: self.label.clone(),
            ..self
        }
    }

    /// The question warns of a loss.
    pub fn at_risk(self) -> Self {
        Self {
            tone: "danger",
            ..self
        }
    }
}

#[derive(Serialize)]
struct StartForm {
    writes: String,
    /// It is the first thing to do.
    is_main: bool,
    /// Why it can't start.
    blocked: Option<String>,
    /// The matches are picked by hand: nothing to draw.
    has_no_draw: bool,
}

/// As `components/actions/menu.html` takes it.
#[derive(Default, Serialize)]
struct MenuItem {
    label: String,
    description: String,
    icon: &'static str,
    href: String,
    opens_new: bool,
    /// The dialog it opens.
    opens: &'static str,
    writes: String,
    body: String,
    confirms: String,
    confirm_label: String,
    tone: &'static str,
    goes_to: String,
}

#[derive(Serialize)]
struct Champion {
    name: String,
    avatar_url: String,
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

/// As `components/tournaments/board_tab.html` takes it.
#[derive(Serialize)]
pub struct BoardTab {
    draw: Option<DrawPicture>,
    /// It may still change.
    is_preview: bool,
    /// When there are several.
    phases: Vec<PageTab>,
    /// Where the matches are picked by hand.
    layout_href: Option<String>,
    /// Its players are not known yet.
    waits: bool,
    /// Not enough entrants.
    is_empty: bool,
    board: Option<BoardPicture>,
    hint: Option<String>,
}

#[derive(Serialize)]
struct DrawPicture {
    /// The last one drawn.
    last: Option<Label>,
    waiting: String,
    revealed: i64,
    total: i64,
    progress: String,
    /// Those before it.
    drawn: Vec<Label>,
}

#[derive(Serialize)]
pub struct Standings {
    headers: Vec<String>,
    rows: Vec<Standing>,
    is_complete: bool,
}

#[derive(Serialize)]
struct Standing {
    placement: String,
    first: bool,
    entrant: Label,
    record: String,
    sets: String,
    points: i64,
}

impl Known<'_> {
    fn tournament(&self) -> &Tournament {
        &self.detail.tournament
    }

    /// Where the bot takes what changes this tournament.
    fn api(&self) -> String {
        format!("{}/{}", self.api, self.tournament().id)
    }

    fn write(&self, label: &str, method: &str, path: &str) -> Write {
        Write::new(text(label), format!("{method} {}{path}", self.api()))
    }

    fn tab_address(&self, tab: Tab) -> String {
        format!(
            "{}?t={}&tab={}",
            self.address,
            self.tournament().id,
            tab.id()
        )
    }

    /// Why it can't start.
    fn blocker(&self) -> Option<String> {
        if self.detail.entrants.len() < 2 {
            Some(text("trn_start_needs_two"))
        } else if self.tournament().vote_minutes > 0 && self.tournament().channel_id.is_none() {
            Some(text("trn_votes_needs_channel"))
        } else {
            None
        }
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
            .map(|history| HistoryRows::of(history, &detail.entrants, &self.api(), self.zone));

        let (status_text, tone) = status_of(status);
        let (publish, start) = self.first_actions();
        Sheet {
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
                    may_score.then(|| self.api()),
                    may_manage.then(|| history.map(|history| history.recent(RECENT))),
                ))),
                Tab::Entrants => {
                    Shown::Entrants(Box::new(EntrantsTab::of(detail, &self.api(), may_manage)))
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
                    MatchForm::of(played, &painter, &self.api(), &here)
                }),
            hand_layout: (may_layout && tab == Tab::Board && asked.layout.is_some())
                .then(|| HandLayout::of(tournament, phase, &phases[phase], &self.api(), &here)),
            follows: detail.draw.as_ref().map(next_reading),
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

    /// Opening the entries comes first, starting next. Without a channel, or for
    /// votes that are ready, a draft starts at once.
    fn first_actions(&self) -> (Option<Write>, Option<StartForm>) {
        let tournament = self.tournament();
        if !self.may_manage || !tournament.status.is_open() {
            return (None, None);
        }
        let blocked = self.blocker();
        let has_ready_votes = tournament.vote_minutes > 0 && blocked.is_none();
        let publish = (tournament.status == Status::Draft && !has_ready_votes)
            .then(|| self.publish())
            .flatten();
        let start = StartForm {
            writes: format!("POST {}/start", self.api()),
            is_main: publish.is_none(),
            blocked,
            has_no_draw: tournament
                .phases
                .iter()
                .any(|phase| phase.source.phase.is_none() && phase.layout.is_some()),
        };
        (publish, Some(start))
    }

    /// `None` without a channel.
    fn publish(&self) -> Option<Write> {
        let tournament = self.tournament();
        let channel = channel_name(tournament.channel_id.as_deref()?, self.channels);
        Some(self.write("trn_btn_publish", "POST", "/publish").asking(
            &text_with("trn_publish_confirm_title", &[("title", &tournament.title)]),
            &text_with("trn_publish_confirm_desc", &[("channel", &channel)]),
        ))
    }

    fn menu(&self, start: Option<&StartForm>) -> Vec<MenuItem> {
        let tournament = self.tournament();
        let status = tournament.status;
        let mut items = Vec::new();
        if let (Some(channel), Some(message)) = (&tournament.channel_id, &tournament.message_id) {
            items.push(MenuItem {
                label: text("trn_btn_discord"),
                icon: "external-link",
                href: format!(
                    "https://discord.com/channels/{}/{channel}/{message}",
                    self.guild_id
                ),
                opens_new: true,
                ..MenuItem::default()
            });
        }
        if !self.may_manage {
            return items;
        }
        if status != Status::Cancelled {
            items.push(MenuItem {
                label: text("trn_btn_edit"),
                icon: "pencil",
                href: format!("{}?edit={}", self.address, tournament.id),
                ..MenuItem::default()
            });
        }
        if start.is_some_and(|start| !start.is_main && start.blocked.is_none()) {
            items.push(MenuItem {
                label: text("trn_btn_start"),
                description: text("trn_menu_start_desc"),
                icon: "play",
                opens: "start-form",
                ..MenuItem::default()
            });
        }
        if status == Status::Draft
            && start.is_some_and(|start| start.is_main)
            && let Some(publish) = self.publish()
        {
            items.push(MenuItem::writing(publish, "send"));
        }
        items.push(MenuItem {
            body: self.copy(),
            goes_to: format!("{}?t={{id}}", self.address),
            ..MenuItem::writing(
                Write::new(text("trn_btn_duplicate"), format!("POST {}", self.api)),
                "copy",
            )
        });
        if status.has_started() {
            let reopen = self.write("trn_btn_reopen", "POST", "/reopen").asking(
                &text("trn_reopen_confirm_title"),
                &text("trn_reopen_confirm_desc"),
            );
            items.push(MenuItem {
                description: text("trn_menu_reopen_desc"),
                ..MenuItem::writing(reopen.at_risk(), "rotate-ccw")
            });
        }
        if !status.is_over() {
            let cancel = self.write("trn_btn_cancel", "POST", "/cancel").asking(
                &text("trn_cancel_confirm_title"),
                &text("trn_cancel_confirm_desc"),
            );
            items.push(MenuItem::writing(cancel.at_risk(), "ban"));
        }
        let delete = self.write("trn_btn_delete", "DELETE", "").asking(
            &text_with("trn_delete_confirm_title", &[("title", &tournament.title)]),
            &text("trn_delete_confirm_desc"),
        );
        items.push(MenuItem {
            goes_to: self.address.to_owned(),
            ..MenuItem::writing(delete, "trash")
        });
        items
    }

    /// Its settings in JSON, without its entrants, its date nor the matches
    /// picked by hand, which name them.
    fn copy(&self) -> String {
        let tournament = self.tournament();
        let title = text_with("trn_copy_title", &[("title", &tournament.title)]);
        let phases: Vec<_> = tournament
            .phases
            .iter()
            .cloned()
            .map(|mut phase| {
                phase.layout = None;
                phase
            })
            .collect();
        json!({
            "title": title.chars().take(LONGEST_TITLE).collect::<String>(),
            "description": tournament.description,
            "channelId": tournament.channel_id,
            "phases": phases,
            "maxEntrants": tournament.max_entrants,
            "requiredRoleIds": tournament.required_role_ids,
            "resultRoleIds": tournament.result_role_ids,
            "scheduledAt": null,
            "voteMinutes": tournament.vote_minutes,
            "votesAtOnce": tournament.votes_at_once,
            "teamSize": tournament.team_size,
        })
        .to_string()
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

    fn board(&self, phase: usize, layout_href: Option<String>, painter: &Painter) -> BoardTab {
        let detail = self.detail;
        let tournament = self.tournament();
        let views = &detail.board.phases;
        let is_empty = detail.entrants.len() < 2;
        let view = views.get(phase);
        let is_played = tournament.status == Status::Running && detail.draw.is_none();
        BoardTab {
            draw: detail
                .draw
                .as_ref()
                .map(|draw| DrawPicture::of(draw, &detail.board, painter)),
            is_preview: !tournament.status.has_started(),
            phases: phase_tabs(&detail.board, phase, |index| {
                format!("{}&phase={index}", self.tab_address(Tab::Board))
            }),
            layout_href,
            waits: detail.draw.is_none() && view.is_some_and(|view| !view.known),
            is_empty,
            board: view.filter(|_| !is_empty).map(|view| painter.draw(view)),
            hint: (is_played && self.may_manage).then(|| {
                text(if tournament.vote_minutes > 0 {
                    "trn_votes_board_hint"
                } else {
                    "trn_board_hint"
                })
            }),
        }
    }
}

/// None for a single phase. `href`: where each one is shown.
fn phase_tabs(board: &Board, opened: usize, href: impl Fn(usize) -> String) -> Vec<PageTab> {
    if board.phases.len() < 2 {
        return Vec::new();
    }
    board
        .phases
        .iter()
        .enumerate()
        .map(|(index, view)| PageTab {
            label: phase_name(&view.name, index),
            icon: if view.complete { "check" } else { "git-branch" },
            href: href(index),
            active: index == opened,
        })
        .collect()
}

impl BoardTab {
    /// For who only follows a tournament that has started. `hint`: what is said
    /// under the board.
    pub fn to_follow(
        board: &Board,
        draw: Option<&Draw>,
        phase: usize,
        painter: &Painter,
        hint: Option<String>,
    ) -> Self {
        let view = board.phases.get(phase);
        Self {
            draw: draw.map(|draw| DrawPicture::of(draw, board, painter)),
            is_preview: false,
            phases: phase_tabs(board, phase, |index| format!("?phase={index}")),
            layout_href: None,
            waits: draw.is_none() && view.is_some_and(|view| !view.known),
            is_empty: false,
            board: view.map(|view| painter.draw(view)),
            hint,
        }
    }
}

impl MenuItem {
    fn writing(write: Write, icon: &'static str) -> Self {
        Self {
            label: write.label,
            icon,
            writes: write.writes,
            body: write.body,
            confirms: write.confirms,
            confirm_label: write.confirm_label,
            tone: write.tone,
            ..Self::default()
        }
    }
}

impl DrawPicture {
    fn of(draw: &Draw, board: &Board, painter: &Painter) -> Self {
        let mut drawn: Vec<_> = board
            .standings
            .iter()
            .map(|standing| &standing.entrant)
            .filter(|entrant| !entrant.placeholder)
            .collect();
        drawn.sort_by_key(|entrant| std::cmp::Reverse(entrant.seed));
        let mut drawn = drawn
            .into_iter()
            .map(|entrant| painter.label(Some(entrant), ""));
        Self {
            last: drawn.next(),
            waiting: text("trn_draw_soon"),
            revealed: draw.revealed,
            total: draw.total,
            progress: text_of(
                "trn_draw_progress",
                &[("count", draw.revealed), ("total", draw.total)],
            ),
            drawn: drawn.collect(),
        }
    }
}

/// When the next name is out, in milliseconds.
pub fn next_reading(draw: &Draw) -> i64 {
    let next = draw.starts_at
        + TimeDelta::milliseconds((draw.revealed + 1).saturating_mul(draw.step_ms))
        + READING_MARGIN;
    (next - Utc::now())
        .clamp(SOONEST_READING, LATEST_READING)
        .num_milliseconds()
}

pub fn standings(board: &Board, painter: &Painter) -> Standings {
    let headers = [
        "trn_col_place",
        "trn_col_entrant",
        "trn_col_record",
        "trn_col_sets",
        "trn_col_points",
    ];
    Standings {
        headers: headers.map(text).to_vec(),
        rows: board
            .standings
            .iter()
            .map(|standing| Standing {
                placement: standing
                    .placement
                    .map_or_else(|| "-".to_owned(), |place| place.to_string()),
                first: standing.placement == Some(1),
                entrant: painter.label(Some(&standing.entrant), ""),
                record: format!("{}-{}", standing.wins, standing.losses),
                sets: format!("{}-{}", standing.sets_won, standing.sets_lost),
                points: standing.points,
            })
            .collect(),
        is_complete: board.complete,
    }
}
