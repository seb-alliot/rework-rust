//! Reads the view opened. The views are sorted by theme: each function looks
//! for the one opened among its own.
use runique::prelude::*;

use crate::{read_address, website};
use dashboard_frame::people::shown_members::MemberFiles;
use server_analytics_activity::{commands, compare, heatmap, traffic, weekly};
use server_analytics_channels::channel_views::{channel_health, channels, reaction_roles};
use server_analytics_exchanges::{
    climate, concentration, content, interactions, mass_mentions, responses, social, words,
};
use server_analytics_frame::{
    advanced,
    filters::Options,
    overview::{self, Ask},
};
use server_analytics_members::{
    boosts, churn, cohorts, engagement, funnel, ghosts, growth, lifecycle, members, server_tags,
};
use server_analytics_staff::{moderation, moderation_advanced, staff};
use server_analytics_tools::{automation, export, questions, saved_views};

/// The view opened, the others left empty, and what stands beside it.
#[derive(Default, Serialize)]
pub(super) struct Views {
    /// The bot didn't answer.
    pub(super) is_unavailable: bool,
    pub(super) overview: Option<overview::Overview>,
    /// Messages or Voice.
    pub(super) traffic: Option<traffic::Traffic>,
    pub(super) heatmap: Option<heatmap::Heatmap>,
    pub(super) weekly: Option<weekly::Weekly>,
    pub(super) commands: Option<commands::Commands>,
    pub(super) compare: Option<compare::Compare>,
    /// The records of the activity.
    pub(super) pulse: Option<advanced::AdvancedActivity>,
    /// The views of Contenu but the words.
    pub(super) content: Option<content::ContentView>,
    pub(super) words: Option<words::Words>,
    /// Salons et catégories.
    pub(super) channels: Option<channels::ChannelTree>,
    pub(super) responses: Option<responses::Responses>,
    /// Under the response times.
    pub(super) mass_mentions: Option<mass_mentions::MassMentions>,
    pub(super) health: Option<channel_health::ChannelHealth>,
    pub(super) concentration: Option<concentration::Concentration>,
    pub(super) reaction_roles: Option<reaction_roles::ReactionRoles>,
    /// Under the active members, in Membres.
    pub(super) members: Option<members::Members>,
    pub(super) engagement: Option<engagement::Engagement>,
    pub(super) lifecycle: Option<lifecycle::Lifecycle>,
    pub(super) social: Option<social::Social>,
    pub(super) interactions: Option<interactions::Interactions>,
    pub(super) server_tags: Option<server_tags::ServerTags>,
    pub(super) boosts: Option<boosts::Boosts>,
    pub(super) ghosts: Option<ghosts::Ghosts>,
    pub(super) growth: Option<growth::Growth>,
    pub(super) funnel: Option<funnel::Funnel>,
    pub(super) cohorts: Option<cohorts::Cohorts>,
    pub(super) churn: Option<churn::Churn>,
    pub(super) moderation: Option<moderation::Moderation>,
    pub(super) climate: Option<climate::Climate>,
    pub(super) staff_directory: Option<staff::Directory>,
    pub(super) staff_performance: Option<staff::Performance>,
    pub(super) staff_tickets: Option<staff::TicketDesk>,
    pub(super) website: Option<website::Website>,
    pub(super) alerts: Option<automation::Alerts>,
    pub(super) reports: Option<automation::Reports>,
    /// The menu of the saved views, which the free plan doesn't have.
    pub(super) saved_views: Option<saved_views::SavedViews>,
    pub(super) questions: Option<questions::Questions>,
    /// The dialog of the export, which the free plan doesn't have either.
    pub(super) export: Option<export::Export>,
    pub(super) moderation_advanced: Option<moderation_advanced::ModerationAdvanced>,
}

pub(super) struct Opened<'a> {
    pub(super) current: Option<&'static str>,
    pub(super) ask: &'a Ask<'a>,
    pub(super) address: &'a str,
    pub(super) options: &'a Options,
    pub(super) members: &'a MemberFiles<'a>,
    pub(super) is_free: bool,
}

pub(super) async fn load_opened(views: &mut Views, opened: &Opened<'_>) {
    load_activity(views, opened).await;
    load_exchanges(views, opened).await;
    load_channels(views, opened).await;
    load_members(views, opened).await;
    load_staff(views, opened).await;
    load_tools(views, opened).await;
}

/// The overview and how active the server is.
async fn load_activity(views: &mut Views, opened: &Opened<'_>) {
    match opened.current {
        Some("overview") => {
            views.overview = overview::load(opened.ask).await;
            views.is_unavailable = views.overview.is_none();
        }
        Some(kind @ ("messages" | "voice")) => {
            views.traffic = traffic::load(opened.ask, kind, opened.members).await;
            views.is_unavailable = views.traffic.is_none();
        }
        Some("members") => {
            let (traffic, overview) = tokio::join!(
                traffic::load(opened.ask, "members", opened.members),
                members::load(opened.ask, opened.members),
            );
            views.traffic = traffic;
            views.members = overview;
            views.is_unavailable = views.traffic.is_none();
        }
        Some("heatmap") => {
            views.heatmap = heatmap::load(opened.ask).await;
            views.is_unavailable = views.heatmap.is_none();
        }
        Some("weekly") => {
            let comparing: weekly::Asked = read_address(opened.address);
            views.weekly = Some(weekly::load(opened.ask, &comparing).await);
        }
        Some("commands") => {
            views.commands = commands::load(opened.ask, opened.members).await;
            views.is_unavailable = views.commands.is_none();
        }
        Some("compare") => {
            let segments: compare::Asked = read_address(opened.address);
            views.compare = Some(compare::load(opened.ask, &segments, opened.options).await);
        }
        Some("pulse") => {
            views.pulse = advanced::activity(opened.ask).await;
            views.is_unavailable = views.pulse.is_none();
        }
        _ => {}
    }
}

/// What the members post, and to whom.
async fn load_exchanges(views: &mut Views, opened: &Opened<'_>) {
    match opened.current {
        Some(view @ ("content" | "emojis" | "stickers" | "gifs" | "sites" | "formatting")) => {
            let shown: content::Asked = read_address(opened.address);
            views.content = content::load(opened.ask, view, &shown).await;
            views.is_unavailable = views.content.is_none();
        }
        Some("words") => views.words = Some(words::load(opened.ask).await),
        Some("responses") => {
            // Each says by itself when it can't be read.
            (views.responses, views.mass_mentions) =
                tokio::join!(responses::load(opened.ask), mass_mentions::load(opened.ask),);
        }
        Some("concentration") => {
            views.concentration = concentration::load(opened.ask).await;
            views.is_unavailable = views.concentration.is_none();
        }
        Some("social") => {
            views.social = social::load(opened.ask, opened.members).await;
            views.is_unavailable = views.social.is_none();
        }
        Some("interactions") => {
            views.interactions = Some(interactions::load(opened.ask, opened.members).await);
        }
        Some("climate") => {
            views.climate = climate::load(opened.ask, opened.members).await;
            views.is_unavailable = views.climate.is_none();
        }
        _ => {}
    }
}

/// The channels.
async fn load_channels(views: &mut Views, opened: &Opened<'_>) {
    match opened.current {
        Some("channels") => {
            let sorted: channels::Asked = read_address(opened.address);
            views.channels = channels::load(opened.ask, &sorted).await;
            views.is_unavailable = views.channels.is_none();
        }
        Some("channel-health") => {
            let sorted: channels::Asked = read_address(opened.address);
            views.health = channel_health::load(opened.ask, &sorted).await;
            views.is_unavailable = views.health.is_none();
        }
        Some("reaction-roles") => {
            views.reaction_roles = reaction_roles::load(opened.ask).await;
            views.is_unavailable = views.reaction_roles.is_none();
        }
        _ => {}
    }
}

/// The members, from their arrival to their departure.
async fn load_members(views: &mut Views, opened: &Opened<'_>) {
    match opened.current {
        Some("engagement") => {
            views.engagement = engagement::load(opened.ask).await;
            views.is_unavailable = views.engagement.is_none();
        }
        Some("lifecycle") => {
            let listed: lifecycle::Asked = read_address(opened.address);
            views.lifecycle = lifecycle::load(opened.ask, &listed, opened.members).await;
            views.is_unavailable = views.lifecycle.is_none();
        }
        Some("server-tags") => {
            views.server_tags = server_tags::load(opened.ask, opened.members).await;
            views.is_unavailable = views.server_tags.is_none();
        }
        Some("boosts") => {
            views.boosts = boosts::load(opened.ask, opened.members).await;
            views.is_unavailable = views.boosts.is_none();
        }
        Some("ghosts") => {
            let silent: ghosts::Asked = read_address(opened.address);
            views.ghosts = ghosts::load(opened.ask, &silent, opened.members).await;
            views.is_unavailable = views.ghosts.is_none();
        }
        Some("growth") => {
            views.growth = growth::load(opened.ask, opened.members, opened.is_free).await;
            views.is_unavailable = views.growth.is_none();
        }
        Some("funnel") => {
            views.funnel = funnel::load(opened.ask).await;
            views.is_unavailable = views.funnel.is_none();
        }
        Some("cohorts") => views.cohorts = Some(cohorts::load(opened.ask).await),
        Some("churn") => {
            views.churn = churn::load(opened.ask, opened.members).await;
            views.is_unavailable = views.churn.is_none();
        }
        _ => {}
    }
}

/// The moderation and the staff.
async fn load_staff(views: &mut Views, opened: &Opened<'_>) {
    match opened.current {
        Some("moderation") => {
            let stopped: moderation::Asked = read_address(opened.address);
            views.moderation =
                moderation::load(opened.ask, &stopped, opened.members, opened.is_free).await;
            views.is_unavailable = views.moderation.is_none();
        }
        Some("staff") => {
            views.staff_directory = staff::directory(opened.ask, opened.members).await;
            views.is_unavailable = views.staff_directory.is_none();
        }
        Some("performance") => {
            views.staff_performance = staff::performance(opened.ask, opened.members).await;
            views.is_unavailable = views.staff_performance.is_none();
        }
        Some("tickets") => {
            views.staff_tickets = staff::tickets(opened.ask, opened.members).await;
            views.is_unavailable = views.staff_tickets.is_none();
        }
        Some("mod-advanced") => {
            views.moderation_advanced = moderation_advanced::load(opened.ask, opened.members).await;
            views.is_unavailable = views.moderation_advanced.is_none();
        }
        _ => {}
    }
}

/// The site of the server, the alerts and the reports.
async fn load_tools(views: &mut Views, opened: &Opened<'_>) {
    match opened.current {
        Some("website") => {
            // The site counts over its own days, read as the AutoMod's are.
            let own: moderation::Asked = read_address(opened.address);
            views.website = website::load(opened.ask, &own.days).await;
            views.is_unavailable = views.website.is_none();
        }
        Some("alerts") => {
            views.alerts = automation::alerts(opened.ask, opened.options).await;
            views.is_unavailable = views.alerts.is_none();
        }
        Some("reports") => {
            views.reports = automation::reports(opened.ask, opened.options).await;
            views.is_unavailable = views.reports.is_none();
        }
        _ => {}
    }
}
