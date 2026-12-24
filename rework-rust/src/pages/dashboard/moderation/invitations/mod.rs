//! `/dashboard/{guild_id}/invitations/{tab}`, as `Invitations.svelte`: the
//! invitation links and what they brought, their provenances, the best
//! inviters and the suspended ones; the sheet of one link, as
//! `InviteDetailsModal.svelte`, opened by `?invite=` or at the old address
//! `/invitations/{code}`.
mod list;
mod saved;
mod sheet;
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

pub use self::writes::{change_inviter, change_link, suspend_inviter};

use self::{
    list::{Figures, Inviter, InvitesTab, SourcesTab, Suspended, Where},
    saved::{Listed, MemberOverview},
    sheet::{Opened, Sheet},
};
use crate::common::response::Failure;
use crate::formulaires::members::SuspendedInviter;
use crate::guild::{analytics::members_overview, members::invitations};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::is_from_htmx,
        measures::CountedTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        route_answers::{query_in, read_answer},
        shown_members::MemberFiles,
        translated_texts::{Texts, number, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/invitations.html";
/// What its tabs, its filters and its buttons change, for htmx.
const PART: &str = "pages/dashboard/moderation/_invitations_content.html";
const PATH: &str = "/invitations";
const MODULE: &str = "members";

const FIRST_TAB: &str = "invites";
const TABS: [(&str, &str, &str); 4] = [
    (FIRST_TAB, "iv_tab_invites", "mail-open"),
    ("sources", "iv_tab_sources", "tags"),
    ("top", "iv_tab_top", "crown"),
    ("suspensions", "iv_tab_suspensions", "user-x"),
];

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// The query of the address, as it came.
pub struct Asked(Vec<(String, String)>);

impl Asked {
    pub fn one(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }

    /// The same address, `changes` set, or taken out when `None`.
    pub fn with(&self, here: &str, changes: &[(&str, Option<&str>)]) -> String {
        let kept = self
            .0
            .iter()
            .filter(|(name, _)| !changes.iter().any(|(key, _)| key == name))
            .cloned();
        let set = changes
            .iter()
            .filter_map(|(key, value)| Some(((*key).to_string(), (*value)?.to_string())));
        address(here, kept.chain(set))
    }

    /// The pairs of the address but `keys`.
    pub fn kept(&self, keys: &[&str]) -> Vec<(String, String)> {
        self.0
            .iter()
            .filter(|(name, _)| !keys.contains(&name.as_str()))
            .cloned()
            .collect()
    }

    /// What a button of the tab `tab` adds to its address: the page then comes
    /// back as it is.
    fn sent_from(&self, tab: &str) -> String {
        let tab = ("tab".to_string(), tab.to_string());
        address("", std::iter::once(tab).chain(self.0.iter().cloned()))
    }

    /// The same address without `keys`.
    pub fn without(&self, here: &str, keys: &[&str]) -> String {
        address(
            here,
            self.0
                .iter()
                .filter(|(name, _)| !keys.contains(&name.as_str()))
                .cloned(),
        )
    }
}

fn address(here: &str, pairs: impl Iterator<Item = (String, String)>) -> String {
    let query: Vec<String> = pairs
        .map(|(key, value)| format!("{key}={}", urlencoding::encode(&value)))
        .collect();
    if query.is_empty() {
        here.to_string()
    } else {
        format!("{here}?{}", query.join("&"))
    }
}

/// What `pages/dashboard/moderation/invitations.html` shows.
#[derive(Serialize)]
struct InvitationsPage {
    is_off: bool,
    modules: String,
    tabs: Vec<CountedTab>,
    tab: &'static str,
    /// The tab, and the same as it is shown but for the sheet.
    here: String,
    refreshed: String,
    /// The page whatever its tab, before the address of a change; and what its
    /// buttons then add, those of the sheet leaving it open.
    address: String,
    query: String,
    sheet_query: String,
    /// Moderates the invitations: suspends, purges, deletes, names.
    may_moderate: bool,
    /// The bot didn't answer.
    is_missing: bool,
    figures: Option<Figures>,
    invites: Option<InvitesTab>,
    sources: Option<SourcesTab>,
    top: Vec<Inviter>,
    suspended: Vec<Suspended>,
    suspends: Option<SuspendedInviter>,
    sheet: Option<Sheet>,
    text: Texts,
}

pub async fn invitations(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    Query(asked): Query<Vec<(String, String)>>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let mut asked = Asked(asked);
    let in_path = in_path
        .ok()
        .and_then(|Path(InPath { tab })| tab)
        .unwrap_or_default();
    // `/invitations/{code}`, the old address of a sheet: the links, the sheet open.
    let is_code = !in_path.is_empty() && !TABS.iter().any(|(tab, ..)| *tab == in_path);
    if is_code && asked.one("invite").is_none() {
        asked.0.push(("invite".to_string(), in_path.clone()));
    }
    show(&engine, &visit, request, &in_path, asked, None).await
}

/// Where the tab `tab` is; the first is at the address of the page itself.
fn address_of(guild_id: &str, tab: &str) -> String {
    let page = link_to(guild_id, PATH);
    if tab == FIRST_TAB {
        page
    } else {
        format!("{page}/{tab}")
    }
}

/// The tab named `asked`, or the first.
fn tab_named(asked: &str) -> &'static str {
    TABS.iter()
        .map(|(tab, ..)| *tab)
        .find(|tab| *tab == asked)
        .unwrap_or(FIRST_TAB)
}

/// The page, or its content for htmx. `form`: the suspension that was refused.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: &str,
    asked: Asked,
    form: Option<SuspendedInviter>,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let tab = tab_named(tab);
    let id = visit.guild_id();
    let page_address = link_to(id, PATH);
    let here = address_of(id, tab);
    let access = visit.member.access;
    let may_moderate = access.can_moderate() || state.may_moderate(MODULE);
    let members = MemberFiles::of(visit, &state);
    let zone = visit.timezone(engine).await?;
    let (listed, overview) = tokio::join!(
        read_answer::<Listed>(invitations::read(visit.engine(), visit.member.clone())),
        async {
            if tab != "sources" {
                return None;
            }
            read_answer::<MemberOverview>(async {
                let month = query_in("/analytics/members/overview?period=30")?;
                members_overview::read(visit.engine(), visit.member.clone(), month).await
            })
            .await
        }
    );
    // The list keeps nothing of the sheet, which may be closed since.
    let of_list = Asked(asked.kept(&sheet::KEYS));
    let query = of_list.sent_from(tab);
    let at = Where {
        asked: &of_list,
        address: &page_address,
        query: &query,
        may_moderate,
        here: &here,
        members: &members,
        zone: &zone,
    };
    let sheet = match asked.one("invite") {
        Some(code) if is_invite_code(code) => Some(
            Sheet::ask(
                visit,
                listed.as_ref(),
                &Opened {
                    code,
                    asked: &asked,
                    here: &here,
                    members: &members,
                    zone: &zone,
                },
            )
            .await,
        ),
        _ => None,
    };
    let suspends = (tab == "suspensions")
        .then(|| form.unwrap_or_else(|| request.form(SuspendedInviter::NAME)));
    let mut page = InvitationsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: Vec::new(),
        tab,
        refreshed: of_list.with(&here, &[]),
        here: here.clone(),
        address: page_address.clone(),
        sheet_query: asked.sent_from(tab),
        query: query.clone(),
        may_moderate,
        is_missing: listed.is_none(),
        figures: None,
        invites: None,
        sources: None,
        top: Vec::new(),
        suspended: Vec::new(),
        suspends,
        sheet,
        text: texts(texts::TEXTS),
    };
    let counts = listed.as_ref().map(|listed| {
        let invites = list::counted(listed);
        let sources = list::sources(&invites).len();
        let top = list::top_inviters(listed, &at).len();
        (invites.len(), sources, top, listed.suspended_inviters.len())
    });
    page.tabs = TABS
        .iter()
        .map(|(each, label, icon)| CountedTab {
            label: text(label),
            icon,
            href: address_of(id, each),
            active: *each == tab,
            count: counts.map(|(invites, sources, top, suspended)| {
                number(match *each {
                    "invites" => invites,
                    "sources" => sources,
                    "top" => top,
                    _ => suspended,
                } as i64)
            }),
        })
        .collect();
    if let Some(listed) = &listed {
        let invites = list::counted(listed);
        let sources = list::sources(&invites);
        page.figures = Some(list::figures(listed, &invites, &sources));
        match tab {
            "sources" => {
                page.sources = Some(list::sources_tab(
                    &invites,
                    &sources,
                    listed.summary.total_joined,
                    overview.map(|overview| overview.tag),
                    &at,
                    may_moderate,
                ));
            }
            "top" => page.top = list::top_inviters(listed, &at),
            "suspensions" => page.suspended = list::suspended(listed, &at),
            _ => page.invites = Some(list::invites_tab(&invites, &at)),
        }
    }
    let template = if is_from_htmx(&request.headers) {
        PART
    } else {
        TEMPLATE
    };
    Ok(render_page(
        request,
        template,
        Some(&shell),
        "invitations",
        &page,
    ))
}

/// As the bot checks it: 2 to 20 letters, digits, `_` and `-`.
fn is_invite_code(code: &str) -> bool {
    (2..=20).contains(&code.len())
        && code
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_')
}
