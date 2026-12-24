//! The staff the page reads, and what the member may see of it.
use runique::prelude::*;

use super::{Asked, DIRECTORY, DISCIPLINE, GRADES, Tab, here, page_content::BlacklistForm};
use crate::staff_management::{
    answer::{Config, ConfigAnswer, Leadership, Member, Members, Metric, Poll, Polls},
    discipline::warnings::WarningForm,
    grades_and_poles::organisation::Organisation,
    team::{directory::View, member_file::MemberFile, person::People},
};
use guild_staff::{self as staff, evaluation::activity_alerts};
use pages_core::dashboard::{
    layout::page_frame::Overview,
    shared::{
        answers::route_answers::read_answer,
        forms::form_choices::Choice,
        page::member_visit::Visit,
        people::{role_rights::RoleRights, shown_members::MemberFiles},
    },
};

/// What the member sees and does here.
pub(super) struct Rights {
    pub(super) is_admin: bool,
    pub(super) sees_directory: bool,
    sees_grades: bool,
    moderates: bool,
    pub(super) manages: bool,
    /// What the bot accepts from them.
    pub(super) writes_directory: bool,
    pub(super) deletes_directory: bool,
    pub(super) writes_grades: bool,
    pub(super) writes_discipline: bool,
    pub(super) deletes_discipline: bool,
}

impl Rights {
    pub(super) fn of(visit: &Visit, state: &Overview) -> Self {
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

    pub(super) fn sees(&self, tab: Tab) -> bool {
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
pub(super) struct Staff {
    /// Who reads the page.
    pub(super) me: String,
    pub(super) rights: Rights,
    pub(super) members: Vec<Member>,
    pub(super) config: Config,
    /// `None` when the bot doesn't answer.
    pub(super) polls: Option<Vec<Poll>>,
    pub(super) metrics: Option<Vec<Metric>>,
}

impl Staff {
    /// `None` when the bot doesn't answer.
    pub(super) async fn ask(visit: &Visit, rights: Rights) -> Option<Self> {
        let (members, config, polls, metrics) = tokio::join!(
            read_answer::<Members>(staff::team::members::read(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<ConfigAnswer>(staff::settings::read(
                visit.engine(),
                visit.member.clone()
            )),
            read_answer::<Polls>(staff::agenda::polls::read(
                visit.engine(),
                visit.member.clone()
            )),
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

    pub(super) fn member(&self, user_id: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.user_id == user_id)
    }

    pub(super) fn active(&self) -> impl Iterator<Item = &Member> {
        self.members
            .iter()
            .filter(|member| !member.is_blacklisted())
    }

    pub(super) fn warnings_in_force(&self) -> usize {
        self.active().map(|member| member.warnings() as usize).sum()
    }

    /// The open polls the member didn't answer.
    pub(super) fn votes_to_give(&self) -> usize {
        let polls = self.polls.iter().flatten();
        polls
            .filter(|poll| !poll.is_closed() && poll.vote_of(&self.me).is_none())
            .count()
    }

    /// Its active members, by name.
    pub(super) fn choices(&self) -> Vec<Choice> {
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

#[derive(Serialize)]
pub(super) struct Permission {
    pub(super) title: String,
    pub(super) description: String,
    /// `None` when the bot doesn't answer.
    pub(super) rights: Option<RoleRights>,
}

/// What the staff knows of one of its members, in their file as a member of the
/// server, with the dialogs it opens.
#[derive(Serialize)]
pub struct StaffFile {
    /// Where its forms are sent.
    pub(super) here: String,
    pub(super) file: MemberFile,
    pub(super) warning_form: Option<WarningForm>,
    pub(super) blacklist_form: Option<BlacklistForm>,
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
