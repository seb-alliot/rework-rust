//! `/dashboard/{guild_id}/analytics`: a bar of categories, then the views of
//! the category, one shown at a time. The address carries the view
//! (`/analytics/emojis`), the period and the filters: the category comes from
//! the view, the old links keep working.
//!
//! Each view says what it follows: every filter, the period alone, or its own
//! window of time.
mod advanced;
mod answers;
mod automation;
mod boosts;
pub mod category_sheet;
mod channel_health;
pub mod channel_sheet;
mod channels;
mod chart_card;
mod churn;
mod climate;
mod cohorts;
mod commands;
mod compare;
mod concentration;
mod content;
mod dates;
mod engagement;
mod export;
mod filters;
mod funnel;
mod ghosts;
mod growth;
mod heatmap;
pub mod home_rankings;
mod interactions;
mod lifecycle;
pub mod member_content;
pub mod member_curve;
mod members;
mod moderation;
mod moderation_advanced;
mod overview;
mod parts;
mod questions;
mod rankings;
mod reaction_roles;
mod responses;
mod saved_views;
mod sections;
pub mod server_sheet;
mod server_tags;
mod sheet_parts;
mod social;
mod staff;
mod texts;
mod time_series;
mod traffic;
mod website;
mod weekly;
mod words;
pub mod writes;

use std::pin::Pin;

use runique::{
    axum::{extract::rejection::PathRejection, http::Uri},
    http::request::Request as Page,
    prelude::*,
    serde::de::DeserializeOwned,
};

use self::{
    advanced::AdvancedActivity,
    channel_health::ChannelHealth,
    channels::ChannelTree,
    commands::Commands,
    compare::Compare,
    concentration::Concentration,
    content::ContentView,
    filters::{FilterPanels, Options, Settings},
    heatmap::Heatmap,
    overview::{Ask, Overview},
    reaction_roles::ReactionRoles,
    responses::Responses,
    sections::{FREE_DAYS, FREE_VIEWS, MOVED_TO_PAGE, Place, SECTIONS, Scope, Section},
    texts::TEXTS,
    traffic::Traffic,
    weekly::Weekly,
    words::Words,
};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::{is_from_htmx, leaving_for},
        measures::PageTab,
        member_visit::{Visit, render_page},
        page_links::link_to,
        route_answers::{query_in, read_answer},
        shown_members::MemberFiles,
        translated_texts::{Texts, text, text_with, texts},
    },
};
use crate::{
    common::response::Failure,
    guild::{analytics::filter_choices, modules::plan::FREE},
};

const TEMPLATE: &str = "pages/dashboard/general/server_analytics.html";
/// Its content alone.
const PART: &str = "pages/dashboard/general/_server_analytics_content.html";
const PATH: &str = "/analytics";
/// The page as the paid offers have it, filled with made-up figures.
const EXAMPLE: &str = "https://kotbo.fr/demo/analytics";

/// The end of the address, absent from the overview's.
#[derive(Deserialize)]
pub struct Address {
    #[serde(default)]
    tab: String,
}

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
    /// The bot didn't answer.
    is_unavailable: bool,
    overview: Option<Overview>,
    /// Messages or Voice.
    traffic: Option<Traffic>,
    heatmap: Option<Heatmap>,
    weekly: Option<Weekly>,
    commands: Option<Commands>,
    compare: Option<Compare>,
    /// The records of the activity.
    pulse: Option<AdvancedActivity>,
    /// The views of Contenu but the words.
    content: Option<ContentView>,
    words: Option<Words>,
    /// Salons et catégories.
    channels: Option<ChannelTree>,
    responses: Option<Responses>,
    health: Option<ChannelHealth>,
    concentration: Option<Concentration>,
    reaction_roles: Option<ReactionRoles>,
    /// Under the active members, in Membres.
    members: Option<members::Members>,
    engagement: Option<engagement::Engagement>,
    lifecycle: Option<lifecycle::Lifecycle>,
    social: Option<social::Social>,
    interactions: Option<interactions::Interactions>,
    server_tags: Option<server_tags::ServerTags>,
    boosts: Option<boosts::Boosts>,
    ghosts: Option<ghosts::Ghosts>,
    growth: Option<growth::Growth>,
    funnel: Option<funnel::Funnel>,
    cohorts: Option<cohorts::Cohorts>,
    churn: Option<churn::Churn>,
    moderation: Option<moderation::Moderation>,
    climate: Option<climate::Climate>,
    staff_directory: Option<staff::Directory>,
    staff_performance: Option<staff::Performance>,
    staff_tickets: Option<staff::TicketDesk>,
    website: Option<website::Website>,
    alerts: Option<automation::Alerts>,
    reports: Option<automation::Reports>,
    /// The menu of the saved views, which the free plan doesn't have.
    saved_views: Option<saved_views::SavedViews>,
    questions: Option<questions::Questions>,
    /// The dialog of the export, which the free plan doesn't have either.
    export: Option<export::Export>,
    moderation_advanced: Option<moderation_advanced::ModerationAdvanced>,
    /// The address of the page, under which it writes, and the server for the live panel.
    here: String,
    guild_id: String,
    text: Texts,
}

#[derive(Serialize)]
struct Bar {
    tabs: Vec<Category>,
    more: Vec<Category>,
    /// « Plus », or the name of the category it holds when open.
    more_label: String,
    /// The same on a phone, where the wide categories are under it too.
    more_label_phone: String,
    more_active: bool,
    more_active_phone: bool,
    elsewhere: Vec<Link>,
}

#[derive(Serialize)]
struct Category {
    label: String,
    href: String,
    active: bool,
    locked: bool,
    /// Under « Plus » on a phone only.
    is_wide: bool,
}

#[derive(Serialize)]
struct Link {
    label: String,
    href: String,
}

/// What a locked view brings, and the example to see it.
#[derive(Serialize)]
struct Locked {
    title: String,
    text: String,
    example: String,
    offers: String,
}

/// What the address asks, for one of the views: each reads its own settings there.
fn asked_in<T: DeserializeOwned + Default>(address: &str) -> T {
    query_in(address)
        .map(|Query(asked)| asked)
        .unwrap_or_default()
}

/// `/analytics` and `/analytics/{tab}`
pub async fn analytics(
    Extension(engine): Extension<AEngine>,
    place: Result<Path<Address>, PathRejection>,
    uri: Uri,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Ok(Path(Address { tab })) = place else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if let Some((_, page)) = MOVED_TO_PAGE.iter().find(|(old, _)| *old == tab) {
        return Ok(leaving_for(&request, &link_to(visit.guild_id(), page)));
    }
    show(&engine, &visit, request, &tab, &uri.to_string()).await
}

/// The view `tab`, as `address` asks for it: the page, or its content alone for htmx. On
/// the heap: the reads of all the views make a large future.
fn show<'a>(
    engine: &'a AEngine,
    visit: &'a Visit,
    request: Page,
    tab: &'a str,
    address: &'a str,
) -> Pin<Box<dyn Future<Output = Result<Response, Failure>> + Send + 'a>> {
    Box::pin(draw(engine, visit, request, tab, address))
}

async fn draw(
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
        asked_in(address),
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
        tabs: if open.len() > 1 {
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
        },
        heading: (open.len() == 1).then(|| text(open[0].label)),
        current: current.map(|view| view.id),
        scope_note: current.and_then(|view| match view.scope {
            Scope::Own => Some(text("anx_scope_own")),
            Scope::Period if settings.scope_count() > 0 => Some(text("anx_period_only_note")),
            _ => None,
        }),
        locked: (!locked_views.is_empty()).then(|| {
            let names: Vec<String> = locked_views.iter().map(|view| text(view.label)).collect();
            let shown = locked_views
                .iter()
                .find(|view| view.id == asked_view.id)
                .unwrap_or(&locked_views[0]);
            Locked {
                title: text_with("anx_tab_locked", &[("tab", &names.join(", "))]),
                text: format!(
                    "{} {}",
                    text(section.description),
                    text_with("anx_free_limit", &[("days", &FREE_DAYS.to_string())])
                ),
                example: format!("{EXAMPLE}/{}", shown.id),
                offers: link_to(visit.guild_id(), "/billing"),
            }
        }),
        is_unavailable: false,
        overview: None,
        traffic: None,
        heatmap: None,
        weekly: None,
        commands: None,
        compare: None,
        pulse: None,
        content: None,
        words: None,
        channels: None,
        responses: None,
        health: None,
        concentration: None,
        reaction_roles: None,
        members: None,
        engagement: None,
        lifecycle: None,
        social: None,
        interactions: None,
        server_tags: None,
        boosts: None,
        ghosts: None,
        growth: None,
        funnel: None,
        cohorts: None,
        churn: None,
        moderation: None,
        climate: None,
        staff_directory: None,
        staff_performance: None,
        staff_tickets: None,
        website: None,
        alerts: None,
        reports: None,
        saved_views: None,
        questions: None,
        export: None,
        moderation_advanced: None,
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
        page.saved_views = Some(saved_views::load(&ask, current_id).await);
        page.export = Some(export::load(&ask, section, current_id));
    }
    let members = MemberFiles::of(visit, &state);
    page.questions = Some(questions::load(&ask, &members));
    match page.current {
        Some("overview") => {
            page.overview = overview::load(&ask).await;
            page.is_unavailable = page.overview.is_none();
        }
        Some(kind @ ("messages" | "voice")) => {
            page.traffic = traffic::load(&ask, kind, &members).await;
            page.is_unavailable = page.traffic.is_none();
        }
        Some("members") => {
            let (traffic, overview) = tokio::join!(
                traffic::load(&ask, "members", &members),
                members::load(&ask, &members),
            );
            page.traffic = traffic;
            page.members = overview;
            page.is_unavailable = page.traffic.is_none();
        }
        Some("heatmap") => {
            page.heatmap = heatmap::load(&ask).await;
            page.is_unavailable = page.heatmap.is_none();
        }
        Some("weekly") => {
            let comparing: weekly::Asked = asked_in(address);
            page.weekly = Some(weekly::load(&ask, &comparing).await);
        }
        Some("commands") => {
            page.commands = commands::load(&ask, &members).await;
            page.is_unavailable = page.commands.is_none();
        }
        Some("compare") => {
            let segments: compare::Asked = asked_in(address);
            page.compare = Some(compare::load(&ask, &segments, &options).await);
        }
        Some("pulse") => {
            page.pulse = advanced::activity(&ask).await;
            page.is_unavailable = page.pulse.is_none();
        }
        Some(view @ ("content" | "emojis" | "stickers" | "gifs" | "sites" | "formatting")) => {
            let shown: content::Asked = asked_in(address);
            page.content = content::load(&ask, view, &shown).await;
            page.is_unavailable = page.content.is_none();
        }
        Some("words") => page.words = Some(words::load(&ask).await),
        Some("channels") => {
            let sorted: channels::Asked = asked_in(address);
            page.channels = channels::load(&ask, &sorted).await;
            page.is_unavailable = page.channels.is_none();
        }
        Some("responses") => {
            page.responses = responses::load(&ask).await;
            page.is_unavailable = page.responses.is_none();
        }
        Some("channel-health") => {
            let sorted: channels::Asked = asked_in(address);
            page.health = channel_health::load(&ask, &sorted).await;
            page.is_unavailable = page.health.is_none();
        }
        Some("concentration") => {
            page.concentration = concentration::load(&ask).await;
            page.is_unavailable = page.concentration.is_none();
        }
        Some("engagement") => {
            page.engagement = engagement::load(&ask).await;
            page.is_unavailable = page.engagement.is_none();
        }
        Some("lifecycle") => {
            let listed: lifecycle::Asked = asked_in(address);
            page.lifecycle = lifecycle::load(&ask, &listed, &members).await;
            page.is_unavailable = page.lifecycle.is_none();
        }
        Some("social") => {
            page.social = social::load(&ask, &members).await;
            page.is_unavailable = page.social.is_none();
        }
        Some("interactions") => {
            page.interactions = Some(interactions::load(&ask, &members).await);
        }
        Some("server-tags") => {
            page.server_tags = server_tags::load(&ask, &members).await;
            page.is_unavailable = page.server_tags.is_none();
        }
        Some("boosts") => {
            page.boosts = boosts::load(&ask, &members).await;
            page.is_unavailable = page.boosts.is_none();
        }
        Some("ghosts") => {
            let silent: ghosts::Asked = asked_in(address);
            page.ghosts = ghosts::load(&ask, &silent, &members).await;
            page.is_unavailable = page.ghosts.is_none();
        }
        Some("growth") => {
            page.growth = growth::load(&ask, &members, is_free).await;
            page.is_unavailable = page.growth.is_none();
        }
        Some("funnel") => {
            page.funnel = funnel::load(&ask).await;
            page.is_unavailable = page.funnel.is_none();
        }
        Some("cohorts") => page.cohorts = Some(cohorts::load(&ask).await),
        Some("churn") => {
            page.churn = churn::load(&ask, &members).await;
            page.is_unavailable = page.churn.is_none();
        }
        Some("moderation") => {
            let stopped: moderation::Asked = asked_in(address);
            page.moderation = moderation::load(&ask, &stopped, &members, is_free).await;
            page.is_unavailable = page.moderation.is_none();
        }
        Some("climate") => {
            page.climate = climate::load(&ask, &members).await;
            page.is_unavailable = page.climate.is_none();
        }
        Some("staff") => {
            page.staff_directory = staff::directory(&ask, &members).await;
            page.is_unavailable = page.staff_directory.is_none();
        }
        Some("performance") => {
            page.staff_performance = staff::performance(&ask, &members).await;
            page.is_unavailable = page.staff_performance.is_none();
        }
        Some("tickets") => {
            page.staff_tickets = staff::tickets(&ask, &members).await;
            page.is_unavailable = page.staff_tickets.is_none();
        }
        Some("website") => {
            // The site counts over its own days, read as the AutoMod's are.
            let own: moderation::Asked = asked_in(address);
            page.website = website::load(&ask, &own.days).await;
            page.is_unavailable = page.website.is_none();
        }
        Some("alerts") => {
            page.alerts = automation::alerts(&ask, &options).await;
            page.is_unavailable = page.alerts.is_none();
        }
        Some("reports") => {
            page.reports = automation::reports(&ask, &options).await;
            page.is_unavailable = page.reports.is_none();
        }
        Some("mod-advanced") => {
            page.moderation_advanced = moderation_advanced::load(&ask, &members).await;
            page.is_unavailable = page.moderation_advanced.is_none();
        }
        Some("reaction-roles") => {
            page.reaction_roles = reaction_roles::load(&ask).await;
            page.is_unavailable = page.reaction_roles.is_none();
        }
        _ => {}
    }
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "analytics", &page))
}

impl Bar {
    fn of(
        settings: &Settings,
        current: &Section,
        is_locked: &dyn Fn(&str) -> bool,
        guild_id: &str,
    ) -> Self {
        let category = |section: &Section| Category {
            label: text(section.label),
            href: settings.href(section.views[0].id, &[]),
            active: section.id == current.id,
            locked: section.views.iter().all(|view| is_locked(view.id)),
            is_wide: section.place == Place::Wide,
        };
        let more_label = if current.place == Place::More {
            text(current.label)
        } else {
            text("anx_nav_more")
        };
        let more_label_phone = if current.place == Place::Main {
            text("anx_nav_more")
        } else {
            text(current.label)
        };
        Self {
            more_label_phone,
            more_active_phone: current.place != Place::Main,
            tabs: SECTIONS
                .iter()
                .filter(|section| section.place != Place::More)
                .map(category)
                .collect(),
            more: SECTIONS
                .iter()
                .filter(|section| section.place != Place::Main)
                .map(category)
                .collect(),
            more_label,
            more_active: current.place == Place::More,
            elsewhere: vec![
                Link {
                    label: text("nav_pulse"),
                    href: link_to(guild_id, "/pulse"),
                },
                Link {
                    label: text("nav_invitations"),
                    href: link_to(guild_id, "/invitations"),
                },
            ],
        }
    }
}
