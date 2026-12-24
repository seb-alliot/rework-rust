//! What the page shows of what is asked.
use runique::prelude::*;

use super::{
    Asked, DIRECTORY, GRADES, PATH, Tab,
    chart_tab::ChartTab,
    figures, here, link_of,
    staff::{Permission, Rights, Staff},
    texts::TEXTS,
};
use crate::staff_management::{
    answer::Config,
    discipline::{
        blacklist::Blacklist,
        warnings::{WarningForm, Warnings},
    },
    figures::Figure,
    grades_and_poles::{
        organisation::Organisation,
        roles::{self, Known, Roles},
        roles_forms::{Panels, RoleDialogs},
    },
    polls::PollList,
    team::{
        activity::{self, Activity},
        clearances,
        directory::{Directory, View},
        member_file::MemberFile,
        member_forms::{AddForm, PolesForm},
        person::People,
    },
};
use base::common::web::response::Failure;
use guild_staff_server as staff_server;
use pages_core::dashboard::{
    layout::page_frame::{self, Shell},
    shared::{
        answers::route_answers::read_answer,
        figures::measures::CountedTab,
        forms::form_choices::{self, Choice},
        page::{member_visit::Visit, page_links::link_to},
        people::{role_rights::RoleRights, shown_members::MemberFiles},
        writing::translated_texts::{Texts, number, text, texts},
    },
};

/// What `pages/dashboard/staff/staff_management.html` shows.
#[derive(Serialize)]
pub(super) struct StaffPage {
    is_off: bool,
    modules: String,
    /// The member sees none of it.
    is_closed: bool,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    /// `/dashboard/{guild_id}/staff-management`, where the forms are sent.
    pub(super) here: String,
    api: String,
    pub(super) text: Texts,
}

#[derive(Serialize)]
pub(super) struct Content {
    figures: Vec<Figure>,
    tabs: Vec<CountedTab>,
    /// One of these, the tab's.
    pub(super) members: Option<Directory>,
    pub(super) roles: Option<Roles>,
    pub(super) panels: Option<Panels>,
    role_dialogs: Option<RoleDialogs>,
    chart: Option<ChartTab>,
    pub(super) warnings: Option<Warnings>,
    blacklist: Option<Blacklist>,
    pub(super) polls: Option<PollList>,
    is_activity: bool,
    activity: Option<Activity>,
    /// Where the staff is listed, for who sees it.
    directory: Option<String>,
    permissions: Option<Vec<Permission>>,
    /// Its dialogs, for who may write.
    pub(super) file: Option<MemberFile>,
    poles_form: Option<PolesForm>,
    add_form: Option<AddForm>,
    warning_form: Option<WarningForm>,
    blacklist_form: Option<BlacklistForm>,
    adds_polls: bool,
    settings: Option<Settings>,
}

#[derive(Serialize)]
pub(super) struct BlacklistForm {
    hint: String,
}

impl BlacklistForm {
    pub(super) fn of(config: &Config) -> Self {
        Self {
            hint: text(if config.is_blacklist_permanent() {
                "sx_blacklist_end_hint_perma"
            } else {
                "sx_blacklist_end_hint"
            }),
        }
    }
}

/// What the warnings lead to, as the dialog shows it.
#[derive(Serialize)]
pub(super) struct Settings {
    is_automatic: bool,
    pub(super) warns_to_demote: i64,
    pub(super) warns_to_blacklist: i64,
    removes_all_roles: bool,
    is_blacklist_permanent: bool,
}

/// `None` for a server the database doesn't know.
pub(super) async fn page_of(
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
        text: texts(TEXTS),
    };
    Ok(Some((shell, page)))
}

/// `None` when the bot doesn't answer.
pub(super) async fn load(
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
        figures: figures::staff_figures(&staff, id),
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

pub(super) fn tabs(staff: &Staff, guild_id: &str, shown: Tab) -> Vec<CountedTab> {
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
