//! Reads the tab opened, and the gallery when it is asked for.
use runique::{chrono_tz::Tz, prelude::*};

use super::Asked;
use crate::{
    saved::{
        AnalyticsAnswer, AssetsAnswer, CatalogAnswer, CommentsAnswer, ForumAnswer, Site, SiteState,
        StaffProfileAnswer, VotesAnswer,
    },
    tab_pages::{
        appearance::{self, Appearance},
        content::{self, Content},
        gallery::{self, Gallery, TemplatesAnswer},
        growth::{self, Growth},
        overview::{self, Overview},
        settings::{self, Settings},
        traffic,
    },
};
use dashboard_frame::visit::member_visit::Visit;
use guild_community_site::{
    SiteMember,
    audience::visits,
    content::{images, templates},
    discussion::{comments, forum::staff_view, votes},
    team::staff_profile,
};
use tools::answers::route_answers::read_answer;

pub(super) struct Opened<'a> {
    pub(super) visit: &'a Visit,
    pub(super) member: &'a SiteMember,
    pub(super) asked: &'a Asked,
    pub(super) state: &'a SiteState,
    pub(super) site: &'a Site,
    pub(super) zone: &'a Tz,
    /// The routes of the site.
    pub(super) api: &'a str,
    /// The page, then the tab opened.
    pub(super) page_address: &'a str,
    pub(super) here: &'a str,
}

pub(super) async fn overview_tab<'a>(opened: &Opened<'a>) -> Option<Overview<'a>> {
    let days = opened
        .asked
        .days
        .as_deref()
        .filter(|days| traffic::PERIODS.contains(days))
        .unwrap_or(traffic::DEFAULT_PERIOD);
    let metric = match opened.asked.metric.as_deref() {
        Some("visitors") => "visitors",
        _ => "views",
    };
    let (profile, report) = tokio::join!(
        read_answer::<StaffProfileAnswer>(staff_profile::read(
            opened.visit.engine(),
            opened.member.clone()
        )),
        async {
            if opened.state.rights.view_stats {
                let over = Query(visits::Asked::over(days));
                let asked = visits::read(opened.visit.engine(), opened.member.clone(), over);
                read_answer::<AnalyticsAnswer>(asked).await
            } else {
                None
            }
        }
    );
    let profile = profile.map(|answer| answer.profile);
    let mut shown = overview::overview(opened.state, opened.visit.guild_id(), profile, opened.zone);
    if let (Some(overview), Some(answer)) = (&mut shown, report) {
        overview.traffic = Some(traffic::traffic(answer.report, opened.here, days, metric));
    }
    shown
}

pub(super) async fn content_tab<'a>(opened: &Opened<'a>, segment: &str) -> Option<Content<'a>> {
    let view = content::view_of(segment, opened.state)?;
    let asked_of = content::Asked {
        search: opened.asked.q.as_deref().unwrap_or_default(),
        guild_id: opened.visit.guild_id(),
        zone: opened.zone,
    };
    let mut shown = content::content(opened.state, view, &asked_of);
    if view == "commentaires" {
        let status = content::COMMENT_STATUSES
            .iter()
            .map(|(status, _)| *status)
            .find(|status| Some(*status) == opened.asked.status.as_deref())
            .unwrap_or(content::COMMENT_STATUSES[0].0);
        let with_status = Query(comments::Asked {
            status: Some(status.to_string()),
        });
        let written = comments::read(opened.visit.engine(), opened.member.clone(), with_status);
        let listed = read_answer::<CommentsAnswer>(written).await;
        let here = format!("{}/commentaires", opened.page_address);
        shown.comments =
            listed.map(|answer| content::comments(answer.comments, status, &here, opened.zone));
    }
    Some(shown)
}

pub(super) async fn appearance_tab<'a>(opened: &Opened<'a>) -> Appearance<'a> {
    let listed =
        read_answer::<AssetsAnswer>(images::read(opened.visit.engine(), opened.member.clone()))
            .await;
    let assets = listed.map(|answer| answer.assets).unwrap_or_default();
    appearance::appearance(opened.state, opened.site, assets, opened.here, opened.zone)
}

pub(super) async fn growth_tab(opened: &Opened<'_>) -> Growth {
    let api = opened.api;
    let may_manage = opened.state.rights.manage;
    let catalog_path = format!("{api}/catalog");
    let (engine, member) = (opened.visit.engine(), opened.member);
    let (votes, forum, catalog) = tokio::join!(
        async {
            if may_manage {
                read_answer::<VotesAnswer>(votes::read(engine.clone(), member.clone())).await
            } else {
                None
            }
        },
        read_answer::<ForumAnswer>(staff_view::read(engine.clone(), member.clone())),
        async {
            // The roles are only picked in the form of a category.
            if may_manage && opened.asked.forum.is_some() {
                opened
                    .visit
                    .ask_bot_at::<CatalogAnswer>(&catalog_path)
                    .await
            } else {
                None
            }
        }
    );
    let answers = growth::Answers {
        votes,
        forum,
        roles: catalog.map(|answer| answer.roles).unwrap_or_default(),
    };
    let asked_of = growth::Asked {
        vote: opened.asked.vote.as_deref(),
        category: opened.asked.forum.as_deref(),
    };
    let site_url = format!("{}{}", opened.state.base_url, opened.site.slug);
    growth::growth(
        answers,
        &asked_of,
        may_manage,
        opened.here,
        &site_url,
        opened.zone,
    )
}

pub(super) async fn settings_tab<'a>(opened: &Opened<'a>) -> Settings<'a> {
    let api = opened.api;
    let path = format!("{api}/catalog");
    let catalog = opened.visit.ask_bot_at::<CatalogAnswer>(&path).await;
    settings::settings(opened.state, opened.site, catalog)
}

/// The templates offered, in the category `asked`.
pub(super) async fn gallery_of<'a>(opened: &Opened<'a>, asked: &'a str) -> Gallery<'a> {
    let asked_of = gallery::Asked {
        gallery: asked,
        category: opened.asked.category.as_deref().unwrap_or_default(),
        search: opened.asked.gq.as_deref().unwrap_or_default(),
    };
    let wanted = Query(templates::Asked::of(asked_of.category(), asked_of.search));
    let templates = templates::read(opened.visit.engine(), opened.member.clone(), wanted);
    let listed = read_answer::<TemplatesAnswer>(templates).await;
    gallery::gallery(listed, &asked_of, opened.here, opened.state.rights.manage)
}
