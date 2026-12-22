//! Who may work on the website of a server.
//!
//! - the whole site: those who manage the server, or who may configure the
//!   section "Site" of the dashboard;
//! - the wiki or the blog: the same, those who may configure or moderate its
//!   section, and the members holding a writer's role named by the site,
//!   who often can't open the dashboard;
//! - the comments: those who manage the site or moderate the blog.
use runique::{axum::http, prelude::*, translation::t};

use super::refused;
use crate::{
    auth::signed_in::SignedIn,
    common::{
        request::{GuildInPath, is_from_dashboard},
        response::{Failure, json_error},
    },
    discord::server,
    entities::{community_site as site, site_page::SitePageKind},
    guild::{
        access::{self, Access, InGuild},
        features::sections::Sections,
    },
};

const SITE: &str = "site";
const WIKI: &str = "site_wiki";
const BLOG: &str = "site_blog";

/// The signed-in member on a server whose site they may work on, for the
/// routes under `/api/site-admin/{guild_id}`. The others are refused before
/// the route runs.
pub struct SiteMember {
    pub user_id: String,
    pub guild_id: String,
    /// The site of the server, when it has one.
    pub site: Option<site::Model>,
    pub manage: bool,
    pub wiki: bool,
    pub blog: bool,
    pub moderate_comments: bool,
    pub view_stats: bool,
}

impl SiteMember {
    /// Whether the member may write the pages of this kind.
    pub fn can_edit(&self, kind: &SitePageKind) -> bool {
        match kind {
            SitePageKind::Wiki => self.wiki,
            SitePageKind::Blog => self.blog,
            SitePageKind::Page => self.manage,
        }
    }
}

impl<S: Send + Sync> FromRequestParts<S> for SiteMember {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut http::request::Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        let SignedIn(session) = SignedIn::from_request_parts(parts, state).await?;
        let path = Path::<GuildInPath>::from_request_parts(parts, state).await;
        let Some(guild_id) = path.ok().and_then(|Path(path)| path.guild_id) else {
            return Err(refused(StatusCode::BAD_REQUEST, "invalid_guild").into_response());
        };
        let is_read = matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS);
        // As for the dashboard's own routes: a write comes from one of its pages.
        if !is_read && !is_from_dashboard(&parts.headers) {
            return Err(json_error(
                StatusCode::FORBIDDEN,
                &t("api.forbidden_origin"),
            ));
        }
        let Some(engine) = parts.extensions.get::<AEngine>().cloned() else {
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        };
        let db = &engine.db;
        let user_id = session.user_id.clone();

        // The site is the server's own, even inside a network.
        let (access, site) = tokio::join!(
            access::resolve(db, &guild_id, &user_id),
            site::Entity::find()
                .filter(site::Column::GuildId.eq(guild_id.as_str()))
                .one(db),
        );
        let access = access.map_err(IntoResponse::into_response)?;
        let site = site.map_err(|error| Failure::from(error).into_response())?;

        let mut member = Self {
            user_id,
            guild_id,
            site,
            manage: false,
            wiki: false,
            blog: false,
            moderate_comments: false,
            view_stats: false,
        };
        if let Some(access) = access {
            let in_guild = InGuild {
                session,
                guild_id: member.guild_id.clone(),
                access,
            };
            let sections = Sections::of_any_module(db, &in_guild)
                .await
                .map_err(IntoResponse::into_response)?;
            let (whole, wiki, blog) = (
                sections.rights(SITE),
                sections.rights(WIKI),
                sections.rights(BLOG),
            );
            member.manage = access.can_manage_settings() || whole.can_configure;
            member.wiki = member.manage || wiki.can_configure || wiki.can_moderate;
            member.blog = member.manage || blog.can_configure || blog.can_moderate;
            member.moderate_comments = member.manage || blog.can_moderate;
            member.view_stats = member.manage || whole.can_view;
            if !is_read && access == Access::BotAdmin {
                access::activity::written(db.clone(), &in_guild, parts);
            }
        }
        if !(member.wiki && member.blog) {
            let (wiki, blog) = member.writes_by_role().await;
            member.wiki |= wiki;
            member.blog |= blog;
        }

        if access.is_some() || member.wiki || member.blog {
            Ok(member)
        } else {
            Err(super::forbidden().into_response())
        }
    }
}

impl SiteMember {
    /// Whether one of the member's roles lets them write the wiki, and the
    /// blog. A member Discord can't tell about holds none, as in the bot.
    async fn writes_by_role(&self) -> (bool, bool) {
        let Some(site) = &self.site else {
            return (false, false);
        };
        let named =
            |roles: &Option<Vec<String>>| roles.as_ref().is_some_and(|roles| !roles.is_empty());
        if !named(&site.wiki_editor_role_ids) && !named(&site.blog_editor_role_ids) {
            return (false, false);
        }
        let known = server::member(&self.guild_id, &self.user_id).await.ok();
        let Some(known) = known.as_deref().and_then(Option::as_ref) else {
            return (false, false);
        };
        let holds =
            |roles: &Option<Vec<String>>| roles.iter().flatten().any(|role| known.has_role(role));
        (
            holds(&site.wiki_editor_role_ids),
            holds(&site.blog_editor_role_ids),
        )
    }
}
