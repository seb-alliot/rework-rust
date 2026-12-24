//! What the page shows of the view opened.
mod views;

use runique::{http::request::Request as Page, prelude::*};

use super::{
    EXAMPLE, PART, PATH, TEMPLATE,
    category_bar::{Bar, Locked},
    read_address, sections,
};
use crate::{
    overview::Ask,
    sections::{FREE_DAYS, FREE_VIEWS, Scope, Section, View},
    texts::TEXTS,
    tools::{
        export,
        filters::{FilterPanels, Options, Settings},
        questions, saved_views,
    },
};
use base::common::web::response::Failure;
use guild_analytics::reading::filter_choices;
use guild_core::modules::plan::FREE;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::read_answer,
        figures::measures::PageTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        people::shown_members::MemberFiles,
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};
use views::{Opened, Views, load_opened};

/// What `pages/dashboard/general/server_analytics.html` shows: one view at a time.
#[derive(Serialize)]
struct AnalyticsPage {
    bar: Bar,
    panels: FilterPanels,
    section_label: String,
    /// The open views of the category, when there are several.
    tabs: Vec<PageTab>,
    /// The name of the only one.
    heading: Option<String>,
    current: Option<&'static str>,
    scope_note: Option<String>,
    locked: Option<Locked>,
    #[serde(flatten)]
    views: Views,
    /// The address of the page, under which it writes, and the server for the live panel.
    here: String,
    guild_id: String,
    text: Texts,
}

pub(super) async fn draw(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: &str,
    address: &str,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_free = state.plan == FREE;
    let is_locked = |view: &str| is_free && !FREE_VIEWS.contains(&view);
    let settings = Settings::of(
        read_address(address),
        visit.guild_id(),
        is_free.then_some(FREE_DAYS),
    );
    let zone = visit.timezone(engine).await?;
    let (section, asked_view) = sections::find(tab);
    let open: Vec<_> = section
        .views
        .iter()
        .filter(|view| !is_locked(view.id))
        .collect();
    let locked_views: Vec<_> = section
        .views
        .iter()
        .filter(|view| is_locked(view.id))
        .collect();
    let current = open
        .iter()
        .find(|view| view.id == asked_view.id)
        .or_else(|| open.first())
        .copied();
    let current_id = current.map_or(asked_view.id, |view| view.id);
    let options =
        read_answer::<Options>(filter_choices::read(visit.engine(), visit.member.clone()))
            .await
            .unwrap_or_default();
    let api = format!("/api/dashboard/guilds/{}", visit.guild_id());
    let here = link_to(visit.guild_id(), PATH);
    let mut page = AnalyticsPage {
        bar: Bar::of(&settings, section, &is_locked, visit.guild_id()),
        panels: FilterPanels::of(&settings, current_id, &options, &zone),
        section_label: text(section.label),
        tabs: view_tabs(&open, current, &settings),
        heading: (open.len() == 1).then(|| text(open[0].label)),
        current: current.map(|view| view.id),
        scope_note: current.and_then(|view| match view.scope {
            Scope::Own => Some(text("anx_scope_own")),
            Scope::Period if settings.scope_count() > 0 => Some(text("anx_period_only_note")),
            _ => None,
        }),
        locked: locked_page(&locked_views, section, asked_view.id, visit.guild_id()),
        views: Views::default(),
        here: here.clone(),
        guild_id: visit.guild_id().to_string(),
        text: texts(TEXTS),
    };
    let ask = Ask {
        visit,
        settings: &settings,
        zone: &zone,
        api,
        here,
        may_delete_any: visit.member.access.can_manage_settings(),
    };
    if !is_free {
        page.views.saved_views = Some(saved_views::load(&ask, current_id).await);
        page.views.export = Some(export::load(&ask, section, current_id));
    }
    let members = MemberFiles::of(visit, &state);
    page.views.questions = Some(questions::load(&ask, &members));
    let opened = Opened {
        current: page.current,
        ask: &ask,
        address,
        options: &options,
        members: &members,
        is_free,
    };
    load_opened(&mut page.views, &opened).await;
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "analytics", &page))
}

/// The open views of the category; none when there is only one.
fn view_tabs(open: &[&View], current: Option<&View>, settings: &Settings) -> Vec<PageTab> {
    if open.len() > 1 {
        open.iter()
            .map(|view| PageTab {
                label: text(view.label),
                icon: "",
                href: settings.href(view.id, &[]),
                active: Some(view.id) == current.map(|current| current.id),
            })
            .collect()
    } else {
        Vec::new()
    }
}

/// What the free plan doesn't show of the category, and an example of it.
fn locked_page(
    locked_views: &[&View],
    section: &Section,
    asked_view: &str,
    guild_id: &str,
) -> Option<Locked> {
    (!locked_views.is_empty()).then(|| {
        let names: Vec<String> = locked_views.iter().map(|view| text(view.label)).collect();
        let shown = locked_views
            .iter()
            .find(|view| view.id == asked_view)
            .unwrap_or(&locked_views[0]);
        Locked {
            title: text_with("anx_tab_locked", &[("tab", &names.join(", "))]),
            text: format!(
                "{} {}",
                text(section.description),
                text_with("anx_free_limit", &[("days", &FREE_DAYS.to_string())])
            ),
            example: format!("{EXAMPLE}/{}", shown.id),
            offers: link_to(guild_id, "/billing"),
        }
    })
}
