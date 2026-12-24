//! `/dashboard/{guild_id}/staff-management/{tab}`: the staff, its chart, its
//! warnings, its blacklist, its polls, how active it is and who sees all that.
mod activity;
mod answer;
mod blacklist;
mod canvas;
mod chart;
mod clearances;
pub mod dates;
mod directory;
mod figures;
mod member_file;
mod member_forms;
mod meter;
mod moves;
mod organisation;
mod person;
mod polls;
mod roles;
mod roles_forms;
mod texts;
mod warnings;
mod writes;

use runique::{
    axum::{
        extract::rejection::{PathRejection, QueryRejection},
        response::Redirect,
    },
    http::request::Request as Page,
    prelude::*,
};

pub use writes::*;

use crate::common::response::Failure;
use crate::guild::staff;
use crate::guild::staff::activity_alerts;
use crate::guild::staff::organisation_chart;
use crate::guild::staff::organisation_schema;
use crate::guild::staff_server;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame::{self, Overview, Shell},
    shared::{
        form_choices::{self, Choice},
        htmx_forms::is_from_htmx,
        measures::CountedTab,
        member_visit::{Visit, render_page},
        page_links::{link_to, query_of},
        role_rights::RoleRights,
        shown_members::MemberFiles,
        translated_texts::{Texts, number, text, texts},
    },
};
use activity::Activity;
use answer::{Config, ConfigAnswer, Leadership, Member, Members, Metric, Poll, Polls};
use blacklist::Blacklist;
use canvas::{Board, CanvasAnswer};
use chart::{Chart, Schema};
use directory::{Directory, View};
use figures::Figure;
use member_file::MemberFile;
use member_forms::{AddForm, PolesForm};
use organisation::Organisation;
use person::People;
use polls::PollList;
use roles::{Known, Roles};
use roles_forms::{Imported, Panels, RoleDialogs};
use warnings::{WarningForm, Warnings};

const TEMPLATE: &str = "pages/dashboard/staff/staff_management.html";
/// What the forms draw again: all of it, without the frame of the dashboard.
const CONTENT: &str = "pages/dashboard/staff/_staff_management_content.html";
/// What the templates call the page.
const NAME: &str = "staff";
const PATH: &str = "/staff-management";
const DIRECTORY: &str = "staff_directory";
const GRADES: &str = "staff_roles";
/// What the bot asks of who warns and blacklists.
const DISCIPLINE: &str = "discipline";

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Members,
    Grades,
    Chart,
    Warnings,
    Blacklist,
    Polls,
    Leadership,
    Permissions,
}

impl Tab {
    const ALL: [(Self, &'static str, &'static str, &'static str); 8] = [
        (Self::Members, "members", "sm_tab_members", "users"),
        (Self::Grades, "roles", "sm_tab_roles", "shield"),
        (Self::Chart, "organigramme", "sm_tab_org", "git-branch"),
        (
            Self::Warnings,
            "warnings",
            "sm_tab_warnings",
            "alert-circle",
        ),
        (Self::Blacklist, "blacklist", "sm_tab_blacklist", "user-x"),
        (Self::Polls, "polls", "sm_tab_polls", "bar-chart"),
        (Self::Leadership, "leadership", "sm_tab_leadership", "crown"),
        (
            Self::Permissions,
            "permissions",
            "sm_tab_permissions",
            "lock",
        ),
    ];

    fn name(self) -> &'static str {
        let own = Self::ALL.into_iter().find(|(each, ..)| *each == self);
        own.map_or("", |(_, name, ..)| name)
    }

    fn named(name: &str) -> Option<Self> {
        let mut tabs = Self::ALL.into_iter();
        let named = tabs.find(|(_, each, ..)| *each == name)?;
        Some(named.0)
    }
}

/// What the member sees and does here.
struct Rights {
    is_admin: bool,
    sees_directory: bool,
    sees_grades: bool,
    moderates: bool,
    manages: bool,
    /// What the bot accepts from them.
    writes_directory: bool,
    deletes_directory: bool,
    writes_grades: bool,
    writes_discipline: bool,
    deletes_discipline: bool,
}

impl Rights {
    fn of(visit: &Visit, state: &Overview) -> Self {
        let is_admin = visit.member.access.can_manage_settings();
        let manages = is_admin || state.may_configure(DIRECTORY) || state.may_configure(GRADES);
        let moderates = manages || state.may_moderate(DIRECTORY) || state.may_moderate(GRADES);
        Self {
            is_admin,
            sees_directory: is_admin || state.may_view(DIRECTORY),
            sees_grades: is_admin || state.may_view(GRADES),
            moderates,
            manages,
            writes_directory: is_admin || state.may_configure(DIRECTORY),
            deletes_directory: is_admin || state.may_delete(DIRECTORY),
            writes_grades: is_admin || state.may_configure(GRADES),
            writes_discipline: is_admin || (moderates && state.may_configure(DISCIPLINE)),
            deletes_discipline: is_admin || (moderates && state.may_delete(DISCIPLINE)),
        }
    }

    fn sees(&self, tab: Tab) -> bool {
        (self.sees_directory || self.sees_grades)
            && match tab {
                Tab::Members | Tab::Chart => self.sees_directory,
                Tab::Grades => self.sees_grades,
                Tab::Warnings | Tab::Blacklist | Tab::Polls | Tab::Leadership => self.moderates,
                Tab::Permissions => self.manages,
            }
    }
}

/// What every tab reads.
struct Staff {
    /// Who reads the page.
    me: String,
    rights: Rights,
    members: Vec<Member>,
    config: Config,
    /// `None` when the bot doesn't answer.
    polls: Option<Vec<Poll>>,
    metrics: Option<Vec<Metric>>,
}

impl Staff {
    /// `None` when the bot doesn't answer.
    async fn ask(visit: &Visit, rights: Rights) -> Option<Self> {
        let (members, config, polls, metrics) = tokio::join!(
            read_answer::<Members>(staff::members::read(visit.engine(), visit.member.clone())),
            read_answer::<ConfigAnswer>(staff::settings::read(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<Polls>(staff::polls::read(visit.engine(), visit.member.clone())),
            read_answer::<Leadership>(activity_alerts::read_for_leadership(
                visit.engine(),
                visit.member.clone()
            )),
        );
        Some(Self {
            me: visit.member.session.user_id.clone(),
            rights,
            members: members?.members,
            config: config?.config,
            polls: polls.map(|answer| answer.polls),
            metrics: metrics.map(|answer| answer.metrics),
        })
    }

    fn member(&self, user_id: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.user_id == user_id)
    }

    fn active(&self) -> impl Iterator<Item = &Member> {
        self.members
            .iter()
            .filter(|member| !member.is_blacklisted())
    }

    fn warnings_in_force(&self) -> usize {
        self.active().map(|member| member.warnings() as usize).sum()
    }

    /// The open polls the member didn't answer.
    fn votes_to_give(&self) -> usize {
        let polls = self.polls.iter().flatten();
        polls
            .filter(|poll| !poll.is_closed() && poll.vote_of(&self.me).is_none())
            .count()
    }

    /// Its active members, by name.
    fn choices(&self) -> Vec<Choice> {
        let mut choices: Vec<_> = self
            .active()
            .map(|member| Choice {
                id: member.user_id.clone(),
                name: member.name(),
            })
            .collect();
        choices.sort_by_cached_key(|choice| choice.name.to_lowercase());
        choices
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    filter: Option<String>,
    q: Option<String>,
    sort: Option<String>,
    /// Whose file is open.
    member: Option<String>,
    /// Whose poles are.
    poles: Option<String>,
    /// The grade edited, `new` for one more, in the pole `in`.
    role: Option<String>,
    #[serde(rename = "in")]
    inside: Option<String>,
    /// The pole edited, `new` for one more.
    pole: Option<String>,
    /// The pole a Discord role is imported in.
    import: Option<String>,
    /// The clearance levels, `all` or the one edited.
    levels: Option<String>,
    /// The panel edited, `new` for one more.
    panel: Option<String>,
    /// `canvas` for the free canvas of the chart.
    mode: Option<String>,
    /// What the import just did, for its dialog.
    #[serde(skip)]
    imported: Option<Imported>,
}

impl Asked {
    /// The page as it is without what the address opens over it.
    fn filters(&self) -> String {
        let of = |value: &Option<String>| value.clone().unwrap_or_default();
        query_of(&[
            ("filter", &of(&self.filter)),
            ("q", &of(&self.q)),
            ("sort", &of(&self.sort)),
            ("mode", &of(&self.mode)),
        ])
    }
}

/// What `pages/dashboard/staff/staff_management.html` shows.
#[derive(Serialize)]
struct StaffPage {
    is_off: bool,
    modules: String,
    /// The member sees none of it.
    is_closed: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// `/dashboard/{guild_id}/staff-management`, where the forms are sent.
    here: String,
    api: String,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    figures: Vec<Figure>,
    tabs: Vec<CountedTab>,
    /// One of these, the tab's.
    members: Option<Directory>,
    roles: Option<Roles>,
    panels: Option<Panels>,
    role_dialogs: Option<RoleDialogs>,
    chart: Option<ChartTab>,
    warnings: Option<Warnings>,
    blacklist: Option<Blacklist>,
    polls: Option<PollList>,
    is_activity: bool,
    activity: Option<Activity>,
    /// Where the staff is listed, for who sees it.
    directory: Option<String>,
    permissions: Option<Vec<Permission>>,
    /// Its dialogs, for who may write.
    file: Option<MemberFile>,
    poles_form: Option<PolesForm>,
    add_form: Option<AddForm>,
    warning_form: Option<WarningForm>,
    blacklist_form: Option<BlacklistForm>,
    adds_polls: bool,
    settings: Option<Settings>,
}

#[derive(Serialize)]
struct Permission {
    title: String,
    description: String,
    /// `None` when the bot doesn't answer.
    rights: Option<RoleRights>,
}

#[derive(Serialize)]
struct BlacklistForm {
    hint: String,
}

impl BlacklistForm {
    fn of(config: &Config) -> Self {
        Self {
            hint: text(if config.is_blacklist_permanent() {
                "sx_blacklist_end_hint_perma"
            } else {
                "sx_blacklist_end_hint"
            }),
        }
    }
}

/// What the staff knows of one of its members, in their file as a member of the
/// server, with the dialogs it opens.
#[derive(Serialize)]
pub struct StaffFile {
    /// Where its forms are sent.
    here: String,
    file: MemberFile,
    warning_form: Option<WarningForm>,
    blacklist_form: Option<BlacklistForm>,
}

impl StaffFile {
    /// Whether who reads it sees the staff.
    pub fn is_open(visit: &Visit, state: &Overview) -> bool {
        let rights = Rights::of(visit, state);
        rights.sees_directory || rights.sees_grades
    }

    /// `None` when the bot doesn't answer, or doesn't have them in the staff.
    pub async fn ask(
        visit: &Visit,
        state: &Overview,
        files: &MemberFiles<'_>,
        zone: &chrono_tz::Tz,
        user_id: &str,
    ) -> Option<Self> {
        let id = visit.guild_id();
        let (staff, organisation) = tokio::join!(
            Staff::ask(visit, Rights::of(visit, state)),
            Organisation::ask(visit),
        );
        let staff = staff?;
        let member = staff.member(user_id)?;
        let asked = Asked::default();
        let view = View::of(id, &asked);
        let people = People {
            scope: (!staff.rights.is_admin)
                .then(|| organisation.scope_of(&staff.me))
                .flatten(),
            staff: &staff,
            organisation: &organisation,
            files,
            zone,
            view: &view,
            here: here(id),
        };
        let writes = staff.rights.writes_discipline;
        Some(Self {
            here: here(id),
            file: MemberFile::load(visit, &people, member)
                .await
                .within_whole_file(),
            warning_form: writes.then(|| WarningForm::of(&staff, &staff.config)),
            blacklist_form: writes.then(|| BlacklistForm::of(&staff.config)),
        })
    }
}

/// What the warnings lead to, as the dialog shows it.
#[derive(Serialize)]
struct Settings {
    is_automatic: bool,
    warns_to_demote: i64,
    warns_to_blacklist: i64,
    removes_all_roles: bool,
    is_blacklist_permanent: bool,
}

pub async fn staff_management(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Ok(Path(InPath { tab: name })) = in_path else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Query(asked) = asked.unwrap_or_default();
    let name = name.as_deref().unwrap_or(Tab::Members.name());
    if name == "tutoring" {
        return Ok(Redirect::to(&link_to(visit.guild_id(), "/tutoring")).into_response());
    }
    let Some(tab) = Tab::named(name) else {
        return Ok(Redirect::to(&link_of(visit.guild_id(), Tab::Members)).into_response());
    };
    let Some((shell, page)) = page_of(&engine, &visit, tab, &asked).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok(if is_from_htmx(&request.headers) {
        render_page(request, CONTENT, None, NAME, &page)
    } else {
        render_page(request, TEMPLATE, Some(&shell), NAME, &page)
    })
}

/// `None` for a server the database doesn't know.
async fn page_of(
    engine: &AEngine,
    visit: &Visit,
    tab: Tab,
    asked: &Asked,
) -> Result<Option<(Shell, StaffPage)>, Failure> {
    let path = format!("{PATH}/{}", tab.name());
    let (shell, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, &path),
        visit.timezone(engine),
    );
    let Some((shell, state)) = shell? else {
        return Ok(None);
    };
    let zone = zone?;
    let rights = Rights::of(visit, &state);
    let is_off = state.is_off(DIRECTORY);
    let is_closed = !rights.sees(tab);
    let content = if is_off || is_closed {
        None
    } else {
        let files = MemberFiles::of(visit, &state);
        load(visit, rights, &files, &zone, tab, asked).await
    };
    let page = StaffPage {
        is_off,
        modules: link_to(visit.guild_id(), "/modules"),
        is_closed,
        content,
        here: here(visit.guild_id()),
        api: format!("/api/dashboard/guilds/{}/staff", visit.guild_id()),
        text: texts(texts::TEXTS),
    };
    Ok(Some((shell, page)))
}

/// `None` when the bot doesn't answer.
async fn load(
    visit: &Visit,
    rights: Rights,
    files: &MemberFiles<'_>,
    zone: &chrono_tz::Tz,
    tab: Tab,
    asked: &Asked,
) -> Option<Content> {
    let id = visit.guild_id();
    let staff = Staff::ask(visit, rights).await?;
    let config = &staff.config;
    let mut content = Content {
        figures: figures::of(&staff, id),
        tabs: tabs(&staff, id, tab),
        members: None,
        roles: None,
        panels: None,
        role_dialogs: None,
        chart: None,
        warnings: None,
        blacklist: None,
        polls: None,
        is_activity: tab == Tab::Leadership,
        activity: None,
        directory: staff
            .rights
            .sees(Tab::Members)
            .then(|| link_of(id, Tab::Members)),
        permissions: None,
        file: None,
        poles_form: None,
        add_form: None,
        warning_form: None,
        blacklist_form: None,
        adds_polls: false,
        settings: staff.rights.manages.then(|| Settings {
            is_automatic: config.is_automatic(),
            warns_to_demote: config.warns_to_demote(),
            warns_to_blacklist: config.warns_to_blacklist(),
            removes_all_roles: config.removes_all_roles(),
            is_blacklist_permanent: config.is_blacklist_permanent(),
        }),
    };
    if staff.rights.writes_discipline {
        content.warning_form =
            matches!(tab, Tab::Members | Tab::Warnings).then(|| WarningForm::of(&staff, config));
        content.blacklist_form =
            matches!(tab, Tab::Members | Tab::Blacklist).then(|| BlacklistForm::of(config));
    }
    match tab {
        Tab::Members => {
            let organisation = Organisation::ask(visit).await;
            let view = View::of(id, asked);
            let people = People {
                scope: (!staff.rights.is_admin)
                    .then(|| organisation.scope_of(&staff.me))
                    .flatten(),
                staff: &staff,
                organisation: &organisation,
                files,
                zone,
                view: &view,
                here: here(id),
            };
            content.members = Some(Directory::of(&people));
            content.add_form = staff
                .rights
                .writes_directory
                .then(|| AddForm::of(&organisation));
            let opened = |user_id: &Option<String>| {
                let member = staff.member(user_id.as_deref()?)?;
                (!member.is_blacklisted()).then_some(member)
            };
            let member = opened(&asked.member);
            if let Some(member) = member {
                content.file = Some(MemberFile::load(visit, &people, member).await);
            }
            content.poles_form = opened(&asked.poles)
                .filter(|edited| people.may_edit(edited))
                .map(|edited| {
                    // Over the file of the member, or over the list.
                    let under = member.map(|member| ("member", member.user_id.as_str()));
                    let closes_to = view.address(under.as_slice());
                    PolesForm::of(&people, edited, closes_to)
                });
        }
        Tab::Warnings => {
            content.warnings = Some(Warnings::load(visit, &staff, files, zone, asked).await);
        }
        Tab::Blacklist => content.blacklist = Some(Blacklist::of(&staff, files, zone)),
        Tab::Polls => {
            content.polls = Some(PollList::of(&staff, id, zone, asked));
            content.adds_polls = true;
        }
        Tab::Leadership => content.activity = activity::load(visit, &staff, files, asked).await,
        Tab::Permissions => {
            let (directory, grades) = tokio::join!(
                RoleRights::ask(visit, DIRECTORY),
                RoleRights::ask(visit, GRADES),
            );
            let permission = |title, description, rights| Permission {
                title: text(title),
                description: text(description),
                rights,
            };
            content.permissions = Some(vec![
                permission(
                    "sm_perms_directory_title",
                    "sm_perms_directory_desc",
                    directory,
                ),
                permission("sm_perms_roles_title", "sm_perms_roles_desc", grades),
            ]);
        }
        Tab::Grades => {
            let (organisation, levels, panels, roles, texts, voices, staff_server) = tokio::join!(
                Organisation::ask(visit),
                clearances::Level::ask_all(visit),
                Panels::ask(visit),
                form_choices::roles(visit),
                form_choices::text_channels(visit),
                form_choices::voice_channels(visit),
                read_answer::<roles::StaffServer>(staff_server::channels::read(
                    visit.engine(),
                    visit.member.clone()
                )),
            );
            let roles = roles.unwrap_or_default().into_iter().map(|role| Choice {
                name: role.name.trim_start_matches('@').to_string(),
                id: role.id,
            });
            let known = Known {
                staff: &staff,
                organisation: &organisation,
                files,
                guild_id: id,
                here: here(id),
                roles: roles.collect(),
                texts: texts.unwrap_or_default(),
                voices: voices.unwrap_or_default(),
                staff_server,
            };
            let levels = levels.unwrap_or_default();
            content.roles = Some(Roles::of(&known));
            content.panels = Some(Panels::of(&known, &panels));
            content.role_dialogs = Some(RoleDialogs::of(&known, asked, &levels, &panels));
        }
        Tab::Chart => content.chart = Some(ChartTab::load(visit, &staff, asked).await),
    }
    Some(content)
}

fn tabs(staff: &Staff, guild_id: &str, shown: Tab) -> Vec<CountedTab> {
    Tab::ALL
        .into_iter()
        .filter(|(tab, ..)| staff.rights.sees(*tab))
        .map(|(tab, _, label, icon)| {
            let count = match tab {
                Tab::Members => staff.active().count(),
                Tab::Warnings => staff.warnings_in_force(),
                Tab::Blacklist => staff.members.len() - staff.active().count(),
                Tab::Polls => staff.votes_to_give(),
                _ => 0,
            };
            CountedTab {
                label: text(label),
                icon,
                href: link_of(guild_id, tab),
                active: tab == shown,
                count: (count > 0).then(|| number(count as i64)),
            }
        })
        .collect()
}

/// Where the forms of the staff are sent.
fn here(guild_id: &str) -> String {
    link_to(guild_id, PATH)
}

fn link_of(guild_id: &str, tab: Tab) -> String {
    link_to(guild_id, &format!("{PATH}/{}", tab.name()))
}

/// The address of a tab with its filters.
fn address(guild_id: &str, tab: Tab, filters: &[(&str, &str)]) -> String {
    format!("{}{}", link_of(guild_id, tab), query_of(filters))
}

/// The chart, or its free canvas.
#[derive(Serialize)]
struct ChartTab {
    modes: Vec<ChartMode>,
    chart: Option<Chart>,
    board: Option<Board>,
    /// The bot didn't answer.
    is_missing: bool,
}

#[derive(Serialize)]
struct ChartMode {
    label: String,
    href: String,
    active: bool,
}

impl ChartTab {
    async fn load(visit: &Visit, staff: &Staff, asked: &Asked) -> Self {
        let id = visit.guild_id();
        let is_canvas = asked.mode.as_deref() == Some("canvas");
        let modes = [
            ("chart", "sm_org_mode_chart"),
            ("canvas", "sm_org_mode_canvas"),
        ]
        .into_iter()
        .map(|(mode, label)| ChartMode {
            label: text(label),
            href: address(
                id,
                Tab::Chart,
                &[("mode", if mode == "chart" { "" } else { mode })],
            ),
            active: is_canvas == (mode == "canvas"),
        })
        .collect();
        let schema = read_answer::<Schema>(organisation_schema::read(
            visit.engine(),
            visit.member.clone(),
        ));
        let (chart, board) = if is_canvas {
            let (schema, saved) = tokio::join!(
                schema,
                read_answer::<CanvasAnswer>(organisation_chart::read(
                    visit.engine(),
                    visit.member.clone()
                ))
            );
            (
                None,
                schema.map(|schema| Board::of(staff, &schema, saved, id)),
            )
        } else {
            let (schema, organisation) = tokio::join!(schema, Organisation::ask(visit));
            (
                schema.map(|schema| Chart::of(staff, &schema, id, organisation.order())),
                None,
            )
        };
        Self {
            modes,
            is_missing: chart.is_none() && board.is_none(),
            chart,
            board,
        }
    }
}
