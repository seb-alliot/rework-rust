//! What the page shows of what is asked.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, MODULE, PART, PATH, TABS, TEMPLATE, address_of, is_invite_code, list, sheet, tab_named,
    texts::TEXTS,
};
use crate::{
    list::{Figures, Inviter, InvitesTab, SourcesTab, Suspended, Where},
    saved::{Listed, MemberOverview},
    sheet::{Opened, Sheet},
};
use base::common::web::response::Failure;
use guild_analytics::headcount::members_overview;
use guild_members::{formulaires::SuspendedInviter, invites::invitations};
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::{query_in, read_answer},
        figures::measures::CountedTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        people::shown_members::MemberFiles,
        writing::translated_texts::{Texts, number, text, texts},
    },
};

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

/// The page, or its content for htmx. `form`: the suspension that was refused.
pub(super) async fn show(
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
        text: texts(TEXTS),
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
