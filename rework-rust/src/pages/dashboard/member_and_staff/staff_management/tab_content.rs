//! What each tab of the page shows.
use runique::prelude::*;

use super::{
    Asked, DIRECTORY, GRADES, Tab,
    chart_tab::ChartTab,
    figures, here, link_of,
    staff::{Permission, Rights, Staff},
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
use dashboard_frame::{
    people::{role_rights::RoleRights, shown_members::MemberFiles},
    visit::{member_visit::Visit, server_choices},
};
use guild_staff_server as staff_server;
use tools::{
    answers::route_answers::read_answer,
    figures::measures::CountedTab,
    forms::form_choices::Choice,
    writing::translated_texts::{number, text},
};

/// The figures and the tabs, then what the tab shown is made of.
#[derive(Default, Serialize)]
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

impl Content {
    /// `None` when the bot doesn't answer.
    pub(super) async fn load(
        visit: &Visit,
        rights: Rights,
        files: &MemberFiles<'_>,
        zone: &runique::chrono_tz::Tz,
        tab: Tab,
        asked: &Asked,
    ) -> Option<Self> {
        let id = visit.guild_id();
        let staff = Staff::ask(visit, rights).await?;
        let mut content = Self::around(&staff, id, tab);
        match tab {
            Tab::Members => {
                content
                    .fill_members(visit, &staff, files, zone, asked)
                    .await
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
            Tab::Permissions => content.permissions = Some(permissions(visit).await),
            Tab::Grades => Box::pin(content.fill_grades(visit, &staff, files, asked)).await,
            Tab::Chart => content.chart = Some(ChartTab::load(visit, &staff, asked).await),
        }
        Some(content)
    }

    /// What is around the tab, and the dialogs of the discipline.
    fn around(staff: &Staff, guild_id: &str, tab: Tab) -> Self {
        let (rights, config) = (&staff.rights, &staff.config);
        let disciplines = |tabs: [Tab; 2]| rights.writes_discipline && tabs.contains(&tab);
        Self {
            figures: figures::staff_figures(staff, guild_id),
            tabs: tabs(staff, guild_id, tab),
            is_activity: tab == Tab::Leadership,
            directory: rights
                .sees(Tab::Members)
                .then(|| link_of(guild_id, Tab::Members)),
            settings: rights.manages.then(|| Settings {
                is_automatic: config.is_automatic(),
                warns_to_demote: config.warns_to_demote(),
                warns_to_blacklist: config.warns_to_blacklist(),
                removes_all_roles: config.removes_all_roles(),
                is_blacklist_permanent: config.is_blacklist_permanent(),
            }),
            warning_form: disciplines([Tab::Members, Tab::Warnings])
                .then(|| WarningForm::of(staff, config)),
            blacklist_form: disciplines([Tab::Members, Tab::Blacklist])
                .then(|| BlacklistForm::of(config)),
            ..Self::default()
        }
    }

    async fn fill_members(
        &mut self,
        visit: &Visit,
        staff: &Staff,
        files: &MemberFiles<'_>,
        zone: &runique::chrono_tz::Tz,
        asked: &Asked,
    ) {
        let id = visit.guild_id();
        let organisation = Organisation::ask(visit).await;
        let view = View::of(id, asked);
        let people = People::of(staff, &organisation, files, zone, &view);
        self.members = Some(Directory::of(&people));
        self.add_form = staff
            .rights
            .writes_directory
            .then(|| AddForm::of(&organisation));
        let opened = |user_id: &Option<String>| {
            let member = staff.member(user_id.as_deref()?)?;
            (!member.is_blacklisted()).then_some(member)
        };
        let member = opened(&asked.member);
        if let Some(member) = member {
            self.file = Some(MemberFile::load(visit, &people, member).await);
        }
        self.poles_form = opened(&asked.poles)
            .filter(|edited| people.may_edit(edited))
            .map(|edited| {
                // Over the file of the member, or over the list.
                let under = member.map(|member| ("member", member.user_id.as_str()));
                let closes_to = view.address(under.as_slice());
                PolesForm::of(&people, edited, closes_to)
            });
    }

    async fn fill_grades(
        &mut self,
        visit: &Visit,
        staff: &Staff,
        files: &MemberFiles<'_>,
        asked: &Asked,
    ) {
        let id = visit.guild_id();
        let (organisation, levels, panels, roles, texts, voices, staff_server) = tokio::join!(
            Organisation::ask(visit),
            clearances::Level::ask_all(visit),
            Panels::ask(visit),
            server_choices::roles(visit),
            server_choices::text_channels(visit),
            server_choices::voice_channels(visit),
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
            staff,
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
        self.roles = Some(Roles::of(&known));
        self.panels = Some(Panels::of(&known, &panels));
        self.role_dialogs = Some(RoleDialogs::of(&known, asked, &levels, &panels));
    }
}

/// Who may do what with the directory and the grades.
async fn permissions(visit: &Visit) -> Vec<Permission> {
    let (directory, grades) = tokio::join!(
        RoleRights::ask(visit, DIRECTORY),
        RoleRights::ask(visit, GRADES),
    );
    let permission = |title, description, rights| Permission {
        title: text(title),
        description: text(description),
        rights,
    };
    vec![
        permission(
            "sm_perms_directory_title",
            "sm_perms_directory_desc",
            directory,
        ),
        permission("sm_perms_roles_title", "sm_perms_roles_desc", grades),
    ]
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
