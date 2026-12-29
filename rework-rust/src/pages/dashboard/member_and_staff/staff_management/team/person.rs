//! A member of the staff as the directory and their file show them, with what
//! may be done to them.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::directory::View;
use crate::staff_management::{
    Staff,
    answer::{Member, Metric},
    dates::tenure,
    discipline::meter::Meter,
    grades_and_poles::organisation::{Organisation, PoleLook, Scope},
    here,
};
use dashboard_frame::people::shown_members::MemberFiles;
use tools::{
    forms::menu_items::MenuItem,
    writing::translated_texts::{day, number, text, text_with},
};

const DAYS_FOLLOWED: f64 = 30.0;
/// The form of what is done without a field: `staff_deeds` of
/// `components/staff/write_forms.html`.
pub const DEEDS: &str = "staff-deeds";

/// As `components/staff/directory.html` takes it.
#[derive(Serialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub handle: String,
    is_tutor: bool,
    /// Since when, said in full.
    suspended: Option<String>,
    grade: String,
    color: String,
    poles: Vec<HeldGrade>,
    /// Their messages of the month; `None` for who the bot doesn't follow.
    messages: Option<String>,
    meter: Meter,
    is_warned: bool,
    tenure: String,
    joined: String,
    /// Where their file opens.
    file: String,
    /// `None` for who may not move them.
    moves: Option<Moves>,
    menu: Vec<MenuItem>,
    menu_label: String,
}

/// A grade in a pole.
#[derive(Serialize)]
pub struct HeldGrade {
    pub pole_id: String,
    pub pole: Option<PoleLook>,
    pub grade: String,
}

/// The grade each button gives: none at an end of the ladder.
#[derive(Serialize)]
struct Moves {
    up: Option<String>,
    down: Option<String>,
}

/// What each of them is made from.
pub struct People<'a> {
    pub staff: &'a Staff,
    pub organisation: &'a Organisation,
    pub scope: Scope,
    pub files: &'a MemberFiles<'a>,
    pub zone: &'a Tz,
    pub view: &'a View<'a>,
    metrics: HashMap<&'a str, &'a Metric>,
    /// Where the forms are sent.
    pub here: String,
}

impl<'a> People<'a> {
    pub fn of(
        staff: &'a Staff,
        organisation: &'a Organisation,
        files: &'a MemberFiles<'a>,
        zone: &'a Tz,
        view: &'a View<'a>,
    ) -> Self {
        let mut metrics = HashMap::new();
        for metric in staff.metrics.iter().flatten() {
            metrics
                .entry(metric.staff_user_id.as_str())
                .or_insert(metric);
        }
        Self {
            scope: (!staff.rights.is_admin)
                .then(|| organisation.scope_of(&staff.me))
                .flatten(),
            staff,
            organisation,
            files,
            zone,
            view,
            metrics,
            here: here(view.guild_id),
        }
    }

    pub fn show(&self, member: &Member) -> Person {
        let named = self.files.show(
            &member.user_id,
            Some(&member.name()),
            member.avatar_url.as_deref(),
        );
        let since = |date: &Option<DateTime<Utc>>| {
            date.map_or_else(String::new, |date| day(&date, self.zone))
        };
        let suspended = member.suspended_at.map(|date| {
            let date = day(&date, self.zone);
            text_with("sx_suspended_since", &[("date", &date)])
        });
        Person {
            name: named.name,
            avatar_url: named.avatar_url,
            handle: member.handle(),
            is_tutor: member.is_tutor,
            suspended,
            color: self.organisation.color_of(&member.grade),
            grade: member.grade.clone(),
            poles: self.poles_of(member),
            messages: self
                .metric(member)
                .map(|metric| number(messages(metric).round() as i64)),
            meter: self.staff.config.meter(member.warnings()),
            is_warned: member.warnings() > 0,
            tenure: member
                .joined_staff_at
                .map_or_else(String::new, |date| tenure(&date)),
            joined: since(&member.joined_staff_at),
            file: self.view.address(&[("member", &member.user_id)]),
            moves: self.moves(member),
            menu: self.menu(member),
            menu_label: text_with("sx_member_menu", &[("name", &member.name())]),
            id: named.id,
        }
    }

    pub fn metric(&self, member: &Member) -> Option<&Metric> {
        self.metrics.get(member.user_id.as_str()).copied()
    }

    pub fn poles_of(&self, member: &Member) -> Vec<HeldGrade> {
        let look = |held: &crate::staff_management::answer::PoleGrade| {
            let pole = held.hierarchy.as_ref();
            pole.or_else(|| self.organisation.pole(&held.hierarchy_id))
                .map(crate::staff_management::grades_and_poles::organisation::Pole::look)
        };
        member
            .hierarchy_grades
            .iter()
            .map(|held| HeldGrade {
                pole_id: held.hierarchy_id.clone(),
                pole: look(held),
                grade: held.grade.clone(),
            })
            .collect()
    }

    pub fn may_edit(&self, member: &Member) -> bool {
        self.staff.rights.writes_directory && self.organisation.may_act_on(member, &self.scope)
    }

    pub fn may_warn(&self, member: &Member) -> bool {
        self.staff.rights.writes_discipline && self.organisation.may_act_on(member, &self.scope)
    }

    fn moves(&self, member: &Member) -> Option<Moves> {
        if !self.may_edit(member) {
            return None;
        }
        let (up, down) = self.organisation.around(member, &self.scope);
        Some(Moves {
            up: up.map(str::to_string),
            down: down.map(str::to_string),
        })
    }

    /// From the most common to the heaviest.
    fn menu(&self, member: &Member) -> Vec<MenuItem> {
        let may_edit = self.may_edit(member);
        let may_warn = self.may_warn(member);
        let is_suspended = member.suspended_at.is_some();
        let address = format!("{}/members/{}", self.here, member.user_id);
        let mut menu = Vec::new();
        if may_warn {
            menu.push(MenuItem {
                label: text("sx_action_warn"),
                description: text("sx_action_warn_desc"),
                icon: "alert-triangle",
                opens: "warn-member",
                ..Default::default()
            });
        }
        if may_edit {
            let (label, icon) = if member.is_tutor {
                ("sm_title_toggle_tutor_remove", "user-check")
            } else {
                ("sm_title_toggle_tutor_add", "user-plus")
            };
            menu.push(MenuItem {
                label: text(label),
                icon,
                sends: format!("{address}/tutor"),
                form: DEEDS,
                ..Default::default()
            });
            menu.push(MenuItem {
                label: text("sm_title_manage_hierarchies"),
                icon: "git-branch",
                href: self.view.address(&[("poles", &member.user_id)]),
                ..Default::default()
            });
            menu.push(if is_suspended {
                MenuItem {
                    label: text("sm_title_unsuspend"),
                    icon: "play",
                    sends: format!("{address}/status/unsuspend"),
                    form: DEEDS,
                    confirms: confirmation_text(
                        "sm_confirm_unsuspend_title",
                        &text("sm_confirm_unsuspend_desc"),
                    ),
                    confirm_label: text("sm_confirm_unsuspend_btn"),
                    ..Default::default()
                }
            } else {
                MenuItem {
                    label: text("sm_title_suspend"),
                    description: text("sx_action_suspend_desc"),
                    icon: "pause",
                    sends: format!("{address}/status/suspend"),
                    form: DEEDS,
                    confirms: confirmation_text(
                        "sm_confirm_suspend_title",
                        &text("sm_confirm_suspend_desc"),
                    ),
                    confirm_label: text("sm_confirm_suspend_btn"),
                    tone: "warning",
                    ..Default::default()
                }
            });
        }
        if may_warn {
            menu.push(MenuItem {
                label: text("sx_action_blacklist"),
                description: text("sx_action_blacklist_desc"),
                icon: "slash",
                opens: "blacklist-member",
                ..Default::default()
            });
        }
        if may_edit {
            menu.push(MenuItem {
                label: text("sm_title_remove_staff"),
                icon: "user-minus",
                sends: format!("{address}/status/remove"),
                form: DEEDS,
                confirms: confirmation_text("sm_confirm_remove_staff_title", &lost_with(member)),
                confirm_label: text("sm_confirm_remove_staff_btn"),
                tone: "danger",
                ..Default::default()
            });
        }
        menu
    }
}

/// How many they wrote over the month.
pub fn messages(metric: &Metric) -> f64 {
    metric.avg30d * DAYS_FOLLOWED
}

fn confirmation_text(question: &str, detail: &str) -> String {
    format!("{}\n\n{detail}", text(question))
}

/// What goes away with who leaves the staff.
fn lost_with(member: &Member) -> String {
    let grade = text_with("sm_impact_staff_grade", &[("grade", &member.grade)]);
    match member.hierarchy_grades.len() {
        0 => format!("• {grade}"),
        count => {
            let count = text_with("sm_impact_staff_hierarchies", &[("n", &count.to_string())]);
            format!("• {grade}\n• {count}")
        }
    }
}
