//! `/dashboard/{guild_id}/staff-management/{tab}`: the staff, its chart, its
//! warnings, its blacklist, its polls, how active it is and who sees all that.
mod answer;
mod chart_tab;
mod chart_views;
pub mod dates;
mod discipline;
mod figures;
mod grades_and_poles;
mod page_content;
mod polls;
mod staff;
mod tab_content;
mod team;
mod texts;
mod writes;

use runique::{
    axum::{
        extract::rejection::{PathRejection, QueryRejection},
        response::Redirect,
    },
    http::request::Request as Page,
    prelude::*,
};

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use grades_and_poles::roles_forms::Imported;
use page_content::page_of;
use staff::Staff;
use tools::{
    forms::htmx_forms::is_from_htmx,
    page::page_links::{link_to, query_of},
};

pub use staff::StaffFile;
pub use writes::*;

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

/// What the scripts of the page read in an attribute.
fn as_json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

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
