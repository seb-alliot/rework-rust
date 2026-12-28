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
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    people::shown_members::MemberFiles,
    visit::member_visit::{Visit, render_page},
};
use guild_analytics::headcount::members_overview;
use guild_members::{formulaires::SuspendedInviter, invites::invitations};
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::CountedTab,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text},
    },
};

/// What `pages/dashboard/moderation/invitations.html` shows.
#[derive(Serialize)]
struct InvitationsPage<'a> {
    /// The name of the server.
    server: String,
    is_off: bool,
    module: PageModule,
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
    invites: Option<InvitesTab<'a>>,
    sources: Option<SourcesTab<'a>>,
    top: Vec<Inviter>,
    suspended: Vec<Suspended<'a>>,
    suspends: Option<SuspendedInviter>,
    sheet: Option<Sheet>,
    text: &'static Texts,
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
    let Some((shell, state)) =
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers).await?
    else {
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
            if tab == "sources" {
                overview_of(visit).await
            } else {
                None
            }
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
    let sheet = opened_sheet(visit, listed.as_ref(), &asked, &at).await;
    let suspends = (tab == "suspensions")
        .then(|| form.unwrap_or_else(|| request.form(SuspendedInviter::NAME)));
    let invites = listed.as_ref().map(list::counted).unwrap_or_default();
    let sources = list::sources(&invites);
    let top = listed
        .as_ref()
        .map(|listed| list::top_inviters(listed, &at))
        .unwrap_or_default();
    let counts = listed.as_ref().map(|listed| Counts {
        invites: invites.len(),
        sources: sources.len(),
        top: top.len(),
        suspended: listed.suspended_inviters.len(),
    });
    let mut page = InvitationsPage {
        server: state.guild_name.clone(),
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, PATH),
        tabs: tabs_of(tab, id, counts.as_ref()),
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
        text: kept_texts(TEXTS),
    };
    if let Some(listed) = &listed {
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
            "top" => page.top = top,
            "suspensions" => page.suspended = list::suspended(listed, &at),
            _ => page.invites = Some(list::invites_tab(&invites, &at)),
        }
    }
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "invitations",
        &page,
    ))
}

/// The sheet of the invitation the address names.
async fn opened_sheet(
    visit: &Visit,
    listed: Option<&Listed>,
    asked: &Asked,
    at: &Where<'_>,
) -> Option<Sheet> {
    let code = asked.one("invite").filter(|code| is_invite_code(code))?;
    let opened = Opened {
        code,
        asked,
        here: at.here,
        members: at.members,
        zone: at.zone,
    };
    Some(Sheet::ask(visit, listed, &opened).await)
}

/// The arrivals of the month, for the tag of the server.
async fn overview_of(visit: &Visit) -> Option<MemberOverview> {
    read_answer::<MemberOverview>(async {
        let month = query_in("/analytics/members/overview?period=30")?;
        Box::pin(members_overview::read(
            visit.engine(),
            visit.member.clone(),
            month,
        ))
        .await
    })
    .await
}

/// How much each tab lists.
struct Counts {
    invites: usize,
    sources: usize,
    top: usize,
    suspended: usize,
}

fn tabs_of(open: &str, guild_id: &str, counts: Option<&Counts>) -> Vec<CountedTab> {
    TABS.iter()
        .map(|(each, label, icon)| CountedTab {
            label: text(label),
            icon,
            href: address_of(guild_id, each),
            active: *each == open,
            count: counts.map(|counts| {
                number(match *each {
                    "invites" => counts.invites,
                    "sources" => counts.sources,
                    "top" => counts.top,
                    _ => counts.suspended,
                } as i64)
            }),
        })
        .collect()
}
