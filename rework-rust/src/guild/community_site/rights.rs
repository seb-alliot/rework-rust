//! Who may work on the website of a server.
//!
//! - the whole site: those who manage the server, or who may configure the
//!   section "Site" of the dashboard;
//! - the wiki or the blog: the same, those who may configure or moderate its
//!   section, and the members holding a writer's role named by the site,
//!   who often can't open the dashboard;
//! - the comments: those who manage the site or moderate the blog.
use runique::{axum::http, prelude::*, translation::t, utils::aliases::ADb};

use super::{agent_lock, refused};
use base_auth::signed_in::SignedIn;
use base_discord::server_content::server;
use base_web::{
    request::{GuildInPath, is_from_dashboard},
    response::{Failure, json_error},
};
use entities_websites::{community_site as site, site_page::SitePageKind};
use guild_core::{
    access::{self, Access, InGuild},
    features::sections::Sections,
};

const SITE: &str = "site";
const WIKI: &str = "site_wiki";
const BLOG: &str = "site_blog";

/// The signed-in member on a server whose site they may work on, for the
/// routes under `/api/site-admin/{guild_id}`. The others are refused before
/// the route runs.
#[derive(Clone)]
pub struct SiteMember {
    pub user_id: String,
    pub guild_id: String,
    /// The site of the server, when it has one.
    pub site: Option<site::Model>,
    /// Whether the member may open the dashboard, and not the site alone.
    pub dashboard: bool,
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

        let (access, member) = tokio::join!(
            access::resolve(db, &guild_id, &user_id),
            Self::without_rights(db, &guild_id, &user_id),
        );
        let access = access.map_err(IntoResponse::into_response)?;
        let mut member = member.map_err(IntoResponse::into_response)?;
        let in_guild = access.map(|access| InGuild {
            session,
            guild_id,
            access,
        });
        if let Some(in_guild) = &in_guild {
            member
                .open_by_sections(db, in_guild)
                .await
                .map_err(IntoResponse::into_response)?;
        }
        member.open_by_role().await;
        if in_guild.is_none() && !member.wiki && !member.blog {
            return Err(super::forbidden().into_response());
        }
        if is_read {
            return Ok(member);
        }
        // An agent holding the site doesn't keep a member from their own card.
        if !parts.uri.path().ends_with("/staff-profile") {
            agent_lock::check(&engine, &member.guild_id)
                .await
                .map_err(IntoResponse::into_response)?;
        }
        if let Some(in_guild) = in_guild.filter(|member| member.access == Access::BotAdmin) {
            access::activity::record_admin_write(db.clone(), &in_guild, parts);
        }
        Ok(member)
    }
}

impl SiteMember {
    /// The rights on the site of someone the gate of the dashboard already let
    /// in, for a page showing it. For reading only.
    pub async fn of(db: &ADb, in_guild: &InGuild) -> Result<Self, Failure> {
        let user_id = &in_guild.session.user_id;
        let mut member = Self::without_rights(db, &in_guild.guild_id, user_id).await?;
        member.open_by_sections(db, in_guild).await?;
        member.open_by_role().await;
        Ok(member)
    }

    /// The same for a page that writes on the site: refused while an agent holds it.
    pub async fn who_writes(engine: &AEngine, in_guild: &InGuild) -> Result<Self, Failure> {
        let (member, unheld) = tokio::join!(
            Self::of(&engine.db, in_guild),
            agent_lock::check(engine, &in_guild.guild_id),
        );
        unheld?;
        member
    }

    /// The member and the site, which is the server's own even inside a
    /// network.
    async fn without_rights(db: &ADb, guild_id: &str, user_id: &str) -> Result<Self, Failure> {
        let site = search!(site::Entity => GuildId eq guild_id)
            .first(db)
            .await?;
        Ok(Self {
            user_id: user_id.to_string(),
            guild_id: guild_id.to_string(),
            site,
            dashboard: false,
            manage: false,
            wiki: false,
            blog: false,
            moderate_comments: false,
            view_stats: false,
        })
    }

    /// Gives what the sections of the dashboard open to the member.
    async fn open_by_sections(&mut self, db: &ADb, in_guild: &InGuild) -> Result<(), Failure> {
        let sections = Sections::of_any_module(db, in_guild).await?;
        let (whole, wiki, blog) = (
            sections.rights(SITE),
            sections.rights(WIKI),
            sections.rights(BLOG),
        );
        self.dashboard = true;
        self.manage = in_guild.access.can_manage_settings() || whole.can_configure;
        self.wiki = self.manage || wiki.can_configure || wiki.can_moderate;
        self.blog = self.manage || blog.can_configure || blog.can_moderate;
        self.moderate_comments = self.manage || blog.can_moderate;
        self.view_stats = self.manage || whole.can_view;
        Ok(())
    }

    /// Gives what the writer's roles named by the site open.
    async fn open_by_role(&mut self) {
        if !(self.wiki && self.blog) {
            let (wiki, blog) = self.writes_by_role().await;
            self.wiki |= wiki;
            self.blog |= blog;
        }
    }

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
