//! `/dashboard/{guild_id}/members/{user_id}/case/{tab}`: the detailed file of a
//! member, as `MemberCaseModal.svelte`. It has an address of its own in place of a
//! window over the page; the tab opened is the only one that asks for its data.
mod accounts;
mod activity;
mod arrivals;
mod identity;
mod logs;
mod messages;
mod rail;
mod said;
mod sanctions;
mod summary;
mod tabs;
mod texts;
mod trend;
mod wellbeing;
mod writes;

use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

pub use self::{
    wellbeing::{add_note, open_case, open_notes},
    writes::{
        OpenedCase, adjust_reputation, ask_verification, change_report, link_account, moderate,
        reset_reputation, unlink_account, write_note,
    },
};

use self::{
    accounts::{Applications, LinkedAccounts, Relations},
    activity::ActivityTab,
    arrivals::Arrivals,
    identity::IdentityTab,
    logs::LogsTab,
    messages::MessagesTab,
    rail::{Action, Rail},
    sanctions::SanctionsTab,
    summary::SummaryTab,
    tabs::{Group, LayoutAnswer, Tab, Tabs},
    wellbeing::Wellbeing,
};
use super::member_sheet::case_file::{CaseFile, Profile};
use crate::guild::{access::Own, members::sheet_layout, wellbeing::status};
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::{
    common::{format::is_discord_id, response::Failure},
    pages::dashboard::{
        general::server_analytics::{
            member_content::MemberContent,
            member_curve::{self, ChartCard},
        },
        layout::page_frame::{self, Overview},
        shared::{
            htmx_forms::{is_from_htmx, leaving_for},
            member_visit::{Visit, render_page},
            page_links::link_to,
            shown_members::MemberFiles,
            translated_texts::{Texts, text, texts},
        },
        staff::staff_management::StaffFile,
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/member_case.html";
/// The file alone, without its page.
const PART: &str = "pages/dashboard/moderation/_member_case_content.html";
const PATH: &str = "/members";
const WELLBEING: &str = "wellbeing";

#[derive(Deserialize)]
pub struct InPath {
    user_id: String,
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// Of the identity: the only changes shown.
    history: Option<String>,
    /// Of the messages.
    q: Option<String>,
    channel: Option<String>,
    from: Option<String>,
    to: Option<String>,
    /// Sent with the filters: an unchecked `deleted` isn't.
    filtered: Option<String>,
    deleted: Option<String>,
    offset: Option<String>,
    /// Of the sanctions: the one whose report is open, and whether it is written.
    sanction: Option<String>,
    edit: Option<String>,
    /// How the curve is drawn; its period is that of the contents too.
    #[serde(flatten)]
    curve: member_curve::Asked,
}

/// What each part of the file is made from.
struct Case<'a> {
    visit: &'a Visit,
    state: &'a Overview,
    file: &'a CaseFile,
    files: &'a MemberFiles<'a>,
    zone: &'a Tz,
    id: &'a str,
    name: &'a str,
    /// `/dashboard/{guild_id}/members/{user_id}/case`
    here: &'a str,
    may_moderate: bool,
}

impl Case<'_> {
    fn profile(&self) -> Option<&Profile> {
        self.file.profile.as_ref()
    }

    /// The address of a tab.
    fn tab(&self, id: &str) -> String {
        format!("{}/{id}", self.here)
    }

    /// The detailed file of someone else.
    fn case_of(&self, id: &str) -> String {
        link_to(self.visit.guild_id(), &format!("{PATH}/{id}/case"))
    }

    fn api(&self) -> String {
        format!("/api/dashboard/guilds/{}", self.visit.guild_id())
    }

    fn sheet_of_invite(&self, code: &str) -> String {
        let code = urlencoding::encode(code);
        link_to(
            self.visit.guild_id(),
            &format!("/invitations?invite={code}"),
        )
    }
}

/// What `pages/dashboard/moderation/member_case.html` shows.
#[derive(Serialize)]
struct CasePage {
    id: String,
    name: String,
    api: String,
    /// Their sheet, which the file opens from.
    sheet: String,
    here: String,
    /// `None` when the bot doesn't know them, or doesn't answer.
    content: Option<Content>,
    is_unknown: bool,
    /// Its tabs then open in the window, and its reports out of it.
    is_in_window: bool,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    rail: Rail,
    /// What may be done to them, for who may.
    actions: Vec<Action>,
    may_moderate: bool,
    is_suspected: bool,
    has_notes: bool,
    note: String,
    /// Shown when there is more than one of each.
    groups: Vec<Group>,
    tab: &'static str,
    /// The part of the tab opened.
    summary: Option<SummaryTab>,
    identity: Option<IdentityTab>,
    activity: Option<ActivityTab>,
    /// Of the statistics; `None` when nothing was recorded.
    curve: Option<ChartCard>,
    posted: Option<MemberContent>,
    messages: Option<MessagesTab>,
    logs: Option<LogsTab>,
    sanctions: Option<SanctionsTab>,
    arrivals: Option<Arrivals>,
    relations: Option<Relations>,
    applications: Option<Applications>,
    linked: Option<LinkedAccounts>,
    wellbeing: Option<Wellbeing>,
    staff: Option<StaffFile>,
}

/// `/wellbeing/status`: what the member may do in the cell.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct CellRights {
    has_case_access: bool,
    can_write_cases: bool,
}

pub async fn member_case(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (id, tab) = match in_path {
        Ok(Path(InPath { user_id, tab })) if is_discord_id(&user_id) => (user_id, tab),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = request.query().unwrap_or_default();
    show(&engine, &visit, request, id, tab, asked).await
}

/// Whether the window of `sheet_window.js` asks, over another page: what it draws
/// again has no name, and it takes the whole page.
fn is_in_window(headers: &HeaderMap) -> bool {
    is_from_htmx(headers) && !headers.contains_key("hx-target")
}

/// The file, or its part when a tab of the page or a write asks for it.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    id: String,
    tab: Option<String>,
    asked: Asked,
) -> Result<Response, Failure> {
    let is_in_window = is_in_window(&request.headers);
    let is_part = is_from_htmx(&request.headers) && !is_in_window;
    let file_path = format!("{PATH}/{id}");
    let (shell, zone, file, layout) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        visit.ask_bot_or_why::<CaseFile>(&file_path),
        read_answer::<LayoutAnswer>(sheet_layout::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let is_unknown = matches!(&file, Err(refusal) if refusal.status == StatusCode::NOT_FOUND);
    let file = file.ok();
    let name = file
        .as_ref()
        .and_then(|file| file.profile.as_ref())
        .and_then(Profile::name)
        .map_or_else(|| text("mb_member_fallback"), str::to_string);
    let sheet = link_to(visit.guild_id(), &file_path);
    let here = format!("{sheet}/case");
    let content = match &file {
        None => None,
        Some(file) => {
            let files = MemberFiles::of(visit, &state);
            let case = Case {
                visit,
                state: &state,
                file,
                files: &files,
                zone: &zone,
                id: &id,
                name: &name,
                here: &here,
                may_moderate: state.may_settle("members", visit.member.access),
            };
            Some(case.content(engine, tab.as_deref(), asked, layout).await?)
        }
    };
    // The scripts and the styles of the staff's tab only come with its page, which
    // also says why there is no file.
    let opened = content.as_ref().map(|content| content.tab);
    let was_staff = OpenedCase::of(visit, &request).is_some_and(|case| case.is_staff());
    if is_part && opened.is_none_or(|tab| tab == Tab::Staff.id() && !was_staff) {
        let tab = opened.map(|tab| format!("/{tab}")).unwrap_or_default();
        return Ok(leaving_for(&request, &format!("{here}{tab}")));
    }
    let page = CasePage {
        api: format!("/api/dashboard/guilds/{}", visit.guild_id()),
        sheet,
        here,
        name,
        content,
        is_unknown,
        is_in_window,
        text: texts(texts::TEXTS),
        id,
    };
    let template = if is_part { PART } else { TEMPLATE };
    Ok(render_page(request, template, Some(&shell), "page", &page))
}

impl Case<'_> {
    async fn content(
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
