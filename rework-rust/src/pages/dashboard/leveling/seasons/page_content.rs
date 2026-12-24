//! What the page shows of what is asked.
use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, ECONOMY, MODULE, PART, PATH, Reader, TEMPLATE,
    current_season::Now,
    page_texts::TEXTS,
    rankings::{All, Board},
};
use crate::{
    answer::{Answer, Season, Status},
    form::Editor,
    standings::Leaderboards,
};
use base::common::web::response::Failure;
use guild_core::access::Own;
use guild_leveling::{formulaires::SeasonDetails, ranked_seasons::season_reading};
use pages_core::dashboard::{
    layout::page_frame::{self, Overview, Shell},
    shared::{
        answers::route_answers::{path_with, read_answer},
        figures::measures::PageTab,
        forms::{
            form_choices::{self, Choice, channel_name},
            htmx_forms::is_from_htmx,
        },
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        people::assignable_roles::AssignableRoles,
        writing::translated_texts::{Texts, day, text, text_with, texts},
    },
};

/// What `pages/dashboard/leveling/_seasons_content.html` shows.
#[derive(Serialize)]
struct SeasonsPage {
    is_off: bool,
    modules: String,
    address: String,
    /// What is asked after it, sent back by the buttons.
    asked: String,
    may_manage: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    tabs: Vec<PageTab>,
    facts: Vec<Fact>,
    /// One of these is shown.
    editor: Option<Editor>,
    board: Option<Board>,
    now: Option<Now>,
    all: Option<All>,
}

/// A line of the panel on the side.
#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
}

#[derive(Serialize)]
pub(super) struct Head {
    pub(super) id: String,
    title: String,
    pub(super) number: String,
    pub(super) status: String,
    tone: &'static str,
    period: String,
}

/// What every answer of the page reads.
pub(super) struct Loaded {
    shell: Shell,
    state: Overview,
    /// `None` when it can't be read.
    pub(super) answer: Option<Answer>,
    pub(super) roles: AssignableRoles,
    pub(super) channels: Vec<Choice>,
    pub(super) zone: Tz,
    pub(super) guild_id: String,
    pub(super) address: String,
    may_manage: bool,
}

/// `None` for a server the database doesn't know.
pub(super) async fn load(engine: &AEngine, visit: &Visit) -> Result<Option<Loaded>, Failure> {
    let (shell, answer, channels, roles, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_answer::<Answer>(season_reading::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        form_choices::writable_channels(visit),
        AssignableRoles::ask(visit),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let mut answer = answer;
    let rights = answer
        .as_mut()
        .and_then(|answer| answer.bot_role_access.take());
    Ok(Some(Loaded {
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        address: link_to(visit.guild_id(), PATH),
        guild_id: visit.guild_id().to_string(),
        channels: channels.unwrap_or_default(),
        roles: roles.given_by(rights),
        zone: zone?,
        shell,
        state,
        answer,
    }))
}

impl Loaded {
    pub(super) fn reader<'a>(&'a self, answer: &'a Answer) -> Reader<'a> {
        Reader {
            answer,
            roles: &self.roles,
            channels: self.channels.clone(),
            economy_is_on: self.state.is_on(ECONOMY),
            may_manage: self.may_manage,
            guild_id: &self.guild_id,
            address: &self.address,
            zone: self.zone,
        }
    }
}

/// The page, or its part for htmx. `sent`: the season that was refused.
pub(super) async fn show(
    visit: &Visit,
    request: Page,
    asked: &Asked,
    loaded: Loaded,
    sent: Option<SeasonDetails>,
) -> Result<Response, Failure> {
    let content = match &loaded.answer {
        None => None,
        Some(answer) => {
            let ranking = match answer.ranking_wanted(asked) {
                Some(id) => {
                    read_answer(async {
                        season_reading::read_leaderboard(
                            visit.engine(),
                            Own(visit.member.clone()),
                            path_with("season_id", id)?,
                        )
                        .await
                    })
                    .await
                }
                None => None,
            };
            let editor = loaded.reader(answer).editor(&request, asked, sent);
            Some(loaded.reader(answer).content(asked, ranking, editor))
        }
    };
    let page = SeasonsPage {
        is_off: loaded.state.is_off(MODULE),
        modules: link_to(visit.guild_id(), "/modules"),
        may_manage: loaded.may_manage,
        content,
        address: loaded.address,
        asked: asked.query(),
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&loaded.shell))
    };
    Ok(render_page(request, template, shell, "seasons", &page))
}

impl Head {
    pub(super) fn of(season: &Season, title: String, period: String) -> Self {
        let (status, tone) = match season.status {
            Status::Upcoming => ("sea_status_upcoming", "primary"),
            Status::Active => ("sea_status_active", "success"),
            Status::Ended => ("sea_status_ended", "neutral"),
        };
        Self {
            id: season.id.clone(),
            title,
            number: format!("#{}", season.number),
            status: text(status),
            tone,
            period,
        }
    }
}

impl Reader<'_> {
    fn content(
        &self,
        asked: &Asked,
        ranking: Option<Leaderboards>,
        editor: Option<Editor>,
    ) -> Content {
        let board = match (&editor, self.answer.board_of(asked)) {
            (None, Some(season)) => Some(season),
            _ => None,
        };
        let shows_tab = editor.is_none() && board.is_none();
        let mut ranking = ranking;
        Content {
            tabs: self.tabs(asked),
            facts: self.facts(),
            editor,
            board: board.map(|season| self.board(season, ranking.take())),
            all: (shows_tab && asked.is_all()).then(|| self.all(asked.metric.as_deref())),
            now: (shows_tab && !asked.is_all()).then(|| self.now(ranking)),
        }
    }

    fn tabs(&self, asked: &Asked) -> Vec<PageTab> {
        let count = self.answer.seasons.len();
        let all = text("sea_tab_all");
        vec![
            PageTab {
                label: text("sea_tab_current"),
                icon: "trophy",
                href: self.address.to_owned(),
                active: !asked.is_all(),
            },
            PageTab {
                label: if count > 0 {
                    format!("{all} ({count})")
                } else {
                    all
                },
                icon: "clock",
                href: self.all_address(),
                active: asked.is_all(),
            },
        ]
    }

    fn editor(&self, request: &Page, asked: &Asked, sent: Option<SeasonDetails>) -> Option<Editor> {
        if !self.may_manage {
            return None;
        }
        let edited = self.answer.edited(asked);
        let is_open = edited.is_some() || asked.new.is_some();
        let action = format!("{}{}", self.address, asked.query());
        is_open.then(|| Editor::of(request, action, edited, sent, self))
    }

    fn facts(&self) -> Vec<Fact> {
        let fact = |label: &str, value: String| Fact {
            label: text(label),
            value,
        };
        let none = || text("sea_status_none");
        let active = self.answer.active_season.as_ref();
        let mut facts = vec![fact(
            "sea_status_current",
            active.map_or_else(none, |season| season.name.clone()),
        )];
        if let Some(season) = active {
            let channel = season.announce_channel_id.as_deref();
            facts.extend([
                fact(
                    "sea_stat_days_left",
                    season.days_left(Utc::now()).to_string(),
                ),
                fact("sea_status_rewards", season.count_rewards().to_string()),
                fact(
                    "sea_announce_channel_label",
                    channel.map_or_else(none, |id| channel_name(id, &self.channels)),
                ),
                fact(
                    "sea_status_auto_renew",
                    text(if season.auto_renew {
                        "sea_status_on"
                    } else {
                        "sea_status_off"
                    }),
                ),
            ]);
        }
        let next = self.answer.next().map(|season| {
            let date = day(&season.start_date, &self.zone);
            text_with(
                "sea_status_next_value",
                &[("name", &season.name), ("date", &date)],
            )
        });
        let last = self.answer.last_ended();
        facts.extend([
            fact("sea_status_next", next.unwrap_or_else(none)),
            fact(
                "sea_status_last_ended",
                last.map_or_else(
                    || text("sea_status_never"),
                    |season| day(&season.end_date, &self.zone),
                ),
            ),
        ]);
        facts
    }
}
