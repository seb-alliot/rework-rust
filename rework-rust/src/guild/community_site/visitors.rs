//! Someone on the website of a server: the site they are on, the language they
//! read it in, and who they are once signed in.
use runique::{
    aliases::ADb,
    axum::{
        body::{Body, Bytes},
        extract::FromRequest,
        http,
    },
    prelude::{serde_json::Value, *},
    translation::Lang,
};

use base_auth::session::session_of;
use base_discord::server_content::server::{self, Member, User};
use base_discord_people::identities::{account_avatar, avatar_of};
use base_web::{limits::rate_limiter, response::Failure};
use base_writing::format::is_row_id;
use entities_websites::{
    community_site as site,
    site_page::{self as page, SiteVisibility},
};
use guild_core::{access, public_page::runs};

const PICTURE: u16 = 128;

/// A site online, as the routes of its visitors need it.
pub struct OpenSite {
    pub id: String,
    pub guild_id: String,
    pub slug: String,
}

/// A request sent by a page of a site: refused before the route runs when that
/// site is not online, suspended, or its module is off.
pub struct Visit {
    pub engine: AEngine,
    pub site: OpenSite,
    pub lang: Lang,
    browser: Option<Session>,
}

#[derive(Deserialize)]
struct SiteInPath {
    site_id: String,
}

#[derive(Deserialize)]
struct Asked {
    #[serde(default)]
    lang: Option<String>,
}

impl<S: Send + Sync> FromRequestParts<S> for Visit {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut http::request::Parts,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        let Path(SiteInPath { site_id }) = Path::from_request_parts(parts, state)
            .await
            .map_err(IntoResponse::into_response)?;
        let asked = Query::<Asked>::from_request_parts(parts, state).await;
        let chosen = asked.ok().and_then(|Query(asked)| asked.lang);
        let lang = language(chosen.as_deref(), &parts.headers);
        let Some(engine) = parts.extensions.get::<AEngine>().cloned() else {
            return Err(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        };
        let site = open_site(&engine.db, &site_id)
            .await
            .map_err(|error| Failure::from(error).into_response())?;
        let Some(site) = site else {
            let why = lang.get("api.site_not_found");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why).into_response());
        };
        Ok(Self {
            engine,
            site,
            lang,
            browser: parts.extensions.get().cloned(),
        })
    }
}

/// The site `site_id` when its visitors may open it.
async fn open_site(db: &ADb, site_id: &str) -> Result<Option<OpenSite>, DbErr> {
    if !is_row_id(site_id) {
        return Ok(None);
    }
    let found = search!(
        site::Entity => Id eq site_id, Published eq true, SuspendedAt isnull
    )
    .into_select()
    .select_only()
    .columns([site::Column::GuildId, site::Column::Slug])
    .into_tuple::<(String, String)>()
    .one(db)
    .await?;
    let Some((guild_id, slug)) = found else {
        return Ok(None);
    };
    let is_running = runs(db, &guild_id, "site").await?;
    Ok(is_running.then(|| OpenSite {
        id: site_id.to_string(),
        guild_id,
        slug,
    }))
}

impl Visit {
    pub fn db(&self) -> &ADb {
        &self.engine.db
    }

    /// A refusal the page shows: `key` is a text of the bot.
    pub fn refused(&self, status: StatusCode, key: &str) -> Failure {
        Failure::refused(status, &self.lang.get(&format!("bot.{key}")))
    }

    pub fn not_found(&self) -> Failure {
        self.refused(StatusCode::NOT_FOUND, "site_err_not_found")
    }

    /// Refuses who does more than `limit` allows.
    pub fn slow_down(&self, limit: &RateLimiter, who: &str) -> Result<(), Failure> {
        if limit.is_allowed(who) {
            Ok(())
        } else {
            Err(self.refused(StatusCode::TOO_MANY_REQUESTS, "site_err_too_many"))
        }
    }

    /// Who reads the page, `None` for someone who isn't signed in.
    pub async fn viewer(&self) -> Result<Option<Viewer>, Failure> {
        let session = session_of(Some(&self.engine), self.browser.as_ref()).await;
        let session = session.map_err(|error| {
            tracing::error!(%error, "session du visiteur illisible");
            self.refused(StatusCode::SERVICE_UNAVAILABLE, "site_error_generic")
        })?;
        match session {
            Some(session) => Viewer::of(self.db(), &self.site.guild_id, &session.user_id)
                .await
                .map(Some),
            None => Ok(None),
        }
    }

    pub async fn signed_in(&self) -> Result<Viewer, Failure> {
        let viewer = self.viewer().await?;
        viewer.ok_or_else(|| self.refused(StatusCode::UNAUTHORIZED, "site_err_login"))
    }

    /// The viewer, refused when they aren't on the server.
    pub async fn member(&self) -> Result<Viewer, Failure> {
        let viewer = self.signed_in().await?;
        if viewer.is_member {
            Ok(viewer)
        } else {
            Err(self.refused(StatusCode::FORBIDDEN, "site_err_member_only"))
        }
    }
}

/// What a page of the site sends, `null` for what can't be read: it then says
/// nothing.
pub struct SentBody(pub Value);

impl<S: Send + Sync> FromRequest<S> for SentBody {
    type Rejection = Response;

    async fn from_request(
        request: http::Request<Body>,
        state: &S,
    ) -> std::result::Result<Self, Response> {
        let body = Bytes::from_request(request, state)
            .await
            .map_err(IntoResponse::into_response)?;
        Ok(Self(serde_json::from_slice(&body).unwrap_or_default()))
    }
}

/// What the site knows of someone signed in.
pub struct Viewer {
    pub user_id: String,
    /// The name they show on the server, else their account's.
    pub name: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub roles: Vec<String>,
    pub is_member: bool,
    /// Whether the dashboard of the server is open to them.
    pub is_staff: bool,
}

impl Viewer {
    async fn of(db: &ADb, guild_id: &str, user_id: &str) -> Result<Self, Failure> {
        let (member, access) = tokio::try_join!(
            async {
                let member = server::member(guild_id, user_id).await;
                member.map_err(Failure::from)
            },
            access::resolve(db, guild_id, user_id),
        )?;
        let is_staff = access.is_some();
        if let Some(member) = member.as_ref() {
            return Ok(Self::here(guild_id, member, is_staff));
        }
        // Discord out of reach only costs their name: they may do nothing here.
        let account = server::ask_user(user_id).await.ok().flatten();
        Ok(Self::elsewhere(user_id, account.as_ref(), is_staff))
    }

    fn here(guild_id: &str, member: &Member, is_staff: bool) -> Self {
        Self {
            user_id: member.id().to_string(),
            name: member.shown_name().to_string(),
            username: member.user.username.clone(),
            avatar_url: avatar_of(guild_id, member, PICTURE),
            roles: member.role_ids().map(str::to_string).collect(),
            is_member: true,
            is_staff,
        }
    }

    fn elsewhere(user_id: &str, account: Option<&User>, is_staff: bool) -> Self {
        let username = account.map_or(user_id, |account| &account.username);
        let shown = account.and_then(|account| account.global_name.as_deref());
        Self {
            user_id: user_id.to_string(),
            name: shown.unwrap_or(username).to_string(),
            username: username.to_string(),
            avatar_url: account.and_then(|account| account_avatar(account, PICTURE)),
            roles: Vec::new(),
            is_member: false,
            is_staff,
        }
    }

    pub fn has_one_of(&self, roles: &[String]) -> bool {
        roles.iter().any(|role| self.roles.contains(role))
    }
}

/// Whether `viewer` may read a page of the site.
pub fn may_read(page: &page::Model, viewer: Option<&Viewer>) -> bool {
    if page.visibility == SiteVisibility::Public {
        return true;
    }
    let Some(viewer) = viewer else {
        return false;
    };
    let roles = || page.visible_role_ids.as_deref().unwrap_or_default();
    viewer.is_staff
        || viewer.is_member
            && match page.visibility {
                SiteVisibility::Members => true,
                SiteVisibility::Roles => viewer.has_one_of(roles()),
                SiteVisibility::Public | SiteVisibility::Staff => false,
            }
}

/// The language of the site's pages: the one in the address, else the first
/// the browser asks for among those the sites speak, else French.
pub fn language(chosen: Option<&str>, headers: &http::HeaderMap) -> Lang {
    fn known(code: &str) -> Option<&'static str> {
        match code {
            "fr" => Some("fr"),
            "en" => Some("en"),
            _ => None,
        }
    }
    let asked = headers
        .get("accept-language")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    let code = chosen.and_then(known).or_else(|| {
        asked
            .split(',')
            .map(|part| {
                part.trim()
                    .chars()
                    .take(2)
                    .collect::<String>()
                    .to_lowercase()
            })
            .find_map(|code| known(&code))
    });
    Lang::from(code.unwrap_or("fr"))
}

/// How often one person may do something on the sites, all of them together.
pub fn a_minute(max: u32) -> RateLimiter {
    rate_limiter(max, 60)
}
