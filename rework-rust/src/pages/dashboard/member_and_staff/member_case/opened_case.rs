//! The file opened: what its page and its tab show.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{Asked, PATH, WELLBEING, trend};
use crate::{
    member_case::{
        rail::{Action, Rail},
        tab_pages::{
            accounts::{Applications, LinkedAccounts, Relations},
            activity::ActivityTab,
            arrivals::Arrivals,
            identity::IdentityTab,
            logs::LogsTab,
            messages::MessagesTab,
            sanctions::SanctionsTab,
            summary::SummaryTab,
            wellbeing::Wellbeing,
        },
        tabs::{Group, LayoutAnswer, Tab, Tabs},
    },
    staff_management::StaffFile,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame::Overview, people::shown_members::MemberFiles, visit::member_visit::Visit,
};
use guild_wellbeing::status;
use page_member_sheet::case_file::{CaseFile, Profile};
use server_analytics_frame::drawing::member_curve::ChartCard;
use server_analytics_members::member_content::MemberContent;
use tools::{
    answers::route_answers::read_answer, forms::htmx_forms::is_from_htmx, page::page_links::link_to,
};

/// What each part of the file is made from.
pub(super) struct Case<'a> {
    pub(super) visit: &'a Visit,
    pub(super) state: &'a Overview,
    pub(super) file: &'a CaseFile,
    pub(super) files: &'a MemberFiles<'a>,
    pub(super) zone: &'a Tz,
    pub(super) id: &'a str,
    pub(super) name: &'a str,
    /// `/dashboard/{guild_id}/members/{user_id}/case`
    pub(super) here: &'a str,
    pub(super) may_moderate: bool,
}

impl Case<'_> {
    pub(super) fn profile(&self) -> Option<&Profile> {
        self.file.profile.as_ref()
    }

    /// The address of a tab.
    pub(super) fn tab(&self, id: &str) -> String {
        format!("{}/{id}", self.here)
    }

    /// The detailed file of someone else.
    pub(super) fn case_of(&self, id: &str) -> String {
        link_to(self.visit.guild_id(), &format!("{PATH}/{id}/case"))
    }

    fn reads_other_accounts(&self) -> bool {
        self.visit.member.access.can_manage_settings() || self.state.may_view("double_accounts")
    }

    pub(super) fn api(&self) -> String {
        format!("/api/dashboard/guilds/{}", self.visit.guild_id())
    }

    pub(super) fn sheet_of_invite(&self, code: &str) -> String {
        let code = urlencoding::encode(code);
        link_to(
            self.visit.guild_id(),
            &format!("/invitations?invite={code}"),
        )
    }
}

#[derive(Serialize)]
pub(super) struct Content {
    pub(super) rail: Rail,
    /// What may be done to them, for who may.
    pub(super) actions: Vec<Action>,
    pub(super) may_moderate: bool,
    pub(super) is_suspected: bool,
    /// Where the report on their other accounts opens.
    pub(super) suspicion: Option<String>,
    pub(super) has_notes: bool,
    pub(super) note: String,
    /// Shown when there is more than one of each.
    pub(super) groups: Vec<Group>,
    pub(super) tab: &'static str,
    /// The part of the tab opened.
    pub(super) summary: Option<SummaryTab>,
    pub(super) identity: Option<IdentityTab>,
    pub(super) activity: Option<ActivityTab>,
    /// Of the statistics; `None` when nothing was recorded.
    pub(super) curve: Option<ChartCard>,
    pub(super) posted: Option<MemberContent>,
    pub(super) messages: Option<MessagesTab>,
    pub(super) logs: Option<LogsTab>,
    pub(super) sanctions: Option<SanctionsTab>,
    pub(super) arrivals: Option<Arrivals>,
    pub(super) relations: Option<Relations>,
    pub(super) applications: Option<Applications>,
    pub(super) linked: Option<LinkedAccounts>,
    pub(super) wellbeing: Option<Wellbeing>,
    pub(super) staff: Option<StaffFile>,
}

/// `/wellbeing/status`: what the member may do in the cell.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CellRights {
    has_case_access: bool,
    can_write_cases: bool,
}

/// Whether the window of `sheet_window.js` asks, over another page: what it draws
/// again has no name, and it takes the whole page.
pub(super) fn is_in_window(headers: &HeaderMap) -> bool {
    is_from_htmx(headers) && !headers.contains_key("hx-target")
}

impl Case<'_> {
    pub(super) async fn content(
        &self,
        engine: &AEngine,
        wanted: Option<&str>,
        asked: Asked,
        layout: Option<LayoutAnswer>,
    ) -> Result<Content, Failure> {
        let (visit, file) = (self.visit, self.file);
        let cell = if self.state.is_off(WELLBEING) {
            None
        } else {
            read_answer::<CellRights>(status::read(visit.engine(), visit.member.clone())).await
        };
        let cell = cell.unwrap_or_default();
        let is_staff = StaffFile::is_open(visit, self.state)
            && self
                .profile()
                .and_then(|profile| profile.staff_grade.as_deref())
                .is_some_and(|grade| !grade.is_empty());
        let tabs = Tabs::of(file, layout, cell.has_case_access, is_staff);
        let tab = tabs.opened(wanted);
        let mut content = Content {
            rail: Rail::of(self),
            actions: if self.may_moderate {
                Action::all(self.name)
            } else {
                Vec::new()
            },
            may_moderate: self.may_moderate,
            is_suspected: file.is_suspected,
            suspicion: self.reads_other_accounts().then(|| {
                let report = format!("/security/accounts/detections?report={}", self.id);
                link_to(visit.guild_id(), &report)
            }),
            has_notes: tabs.has(Tab::Notes),
            note: self
                .profile()
                .and_then(|profile| profile.moderator_note.clone())
                .unwrap_or_default(),
            groups: tabs.groups(tab, self.here),
            tab: tab.id(),
            summary: None,
            identity: None,
            activity: None,
            curve: None,
            posted: None,
            messages: None,
            logs: None,
            sanctions: None,
            arrivals: None,
            relations: None,
            applications: None,
            linked: None,
            wellbeing: None,
            staff: None,
        };
        match tab {
            Tab::Summary => {
                let (curve, summary) = tokio::join!(
                    trend::curve(self, asked.curve, self.here),
                    SummaryTab::of(self),
                );
                content.curve = curve;
                content.summary = Some(summary);
            }
            Tab::Identity => {
                content.identity = Some(IdentityTab::of(self, asked.history.as_deref()));
            }
            Tab::Activity => content.activity = Some(ActivityTab::ask(self).await),
            Tab::Statistics => {
                content.curve = trend::curve(self, asked.curve, &self.tab(tab.id())).await;
            }
            Tab::Contents => {
                let here = self.tab(tab.id());
                let period = asked.curve.period();
                content.posted = Some(MemberContent::ask(visit, self.id, period, &here).await);
            }
            Tab::Messages => {
                content.messages = Some(MessagesTab::ask(self, engine, &asked).await?);
            }
            Tab::Logs => content.logs = Some(LogsTab::of(self).await),
            Tab::Sanctions => content.sanctions = Some(SanctionsTab::ask(self, &asked).await),
            Tab::Applications => content.applications = Some(Applications::of(self)),
            Tab::Invites => content.arrivals = Some(Arrivals::of(self)),
            Tab::Connections => content.relations = Some(Relations::of(self)),
            Tab::Linked => content.linked = Some(LinkedAccounts::of(self)),
            Tab::Notes => {}
            Tab::Wellbeing => {
                content.wellbeing = Some(Wellbeing::ask(self, cell.can_write_cases).await);
            }
            Tab::Staff => {
                content.staff =
                    StaffFile::ask(visit, self.state, self.files, self.zone, self.id).await;
            }
        }
        Ok(content)
    }
}
