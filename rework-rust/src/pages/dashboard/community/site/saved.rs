//! What is known of a community site, as `/api/site-admin/{guild}` gives it.
use chrono::{DateTime, Utc};
use runique::prelude::Deserialize;
use runique::prelude::serde_json::Value;

/// `GET /api/site-admin/{guild}`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SiteState {
    pub site: Option<Site>,
    pub pages: Vec<PageSummary>,
    pub rights: Rights,
    pub modules: Modules,
    /// Where the sites are served: the slug of one follows it.
    pub base_url: String,
    /// The whole site before it is online, for who manages it.
    pub preview_url: Option<String>,
    pub suggested_slug: Option<String>,
    /// The server on Discord: what the site takes when it has no own.
    pub guild: Option<Server>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Server {
    pub name: String,
    pub icon_url: Option<String>,
    pub banner_url: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Site {
    pub id: String,
    pub slug: String,
    pub published: bool,
    pub name: Option<String>,
    pub tagline: Option<String>,
    pub logo_url: Option<String>,
    pub banner_url: Option<String>,
    pub favicon_url: Option<String>,
    pub theme: String,
    /// The owner's settings over the theme, as saved.
    pub theme_settings: Value,
    pub custom_css: Option<String>,
    pub navigation: Vec<NavItem>,
    pub home_page_id: Option<String>,
    pub settings: Settings,
    /// What the activity on the site earns; on unless `enabled` is false.
    pub rewards: Value,
    pub wiki_editor_role_ids: Vec<String>,
    pub blog_editor_role_ids: Vec<String>,
    pub wiki_announce_channel_id: Option<String>,
    pub blog_announce_channel_id: Option<String>,
    pub suspended_at: Option<String>,
    pub suspended_reason: Option<String>,
}

/// The settings of a site, kept as saved: the bot merges what it is sent back.
#[derive(Deserialize, Default)]
#[serde(transparent)]
pub struct Settings(pub Value);

impl Settings {
    /// The gallery template applied last.
    pub fn template_id(&self) -> Option<&str> {
        self.0.get("templateId")?.as_str()
    }

    /// The member closed the prompt that offers the gallery.
    pub fn template_prompt_dismissed(&self) -> bool {
        self.0.get("templatePromptDismissed") == Some(&Value::Bool(true))
    }

    /// When the template applied last, which can still be undone, was applied.
    /// The inner none: there is one, without a readable date.
    pub fn template_undo(&self) -> Option<Option<DateTime<Utc>>> {
        let undo = self.0.get("templateUndo").filter(|undo| undo.is_object())?;
        Some(
            undo.get("appliedAt")
                .and_then(Value::as_str)
                .and_then(|at| at.parse().ok()),
        )
    }

    /// On unless it was turned off.
    pub fn is_not_off(&self, name: &str) -> bool {
        self.0.get(name) != Some(&Value::Bool(false))
    }

    /// What makes the site fill itself, as saved.
    pub fn auto(&self) -> &Value {
        self.0.get("auto").unwrap_or(&Value::Null)
    }
}

/// An entry of the site's menu; those under it go one level deep.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct NavItem {
    pub id: String,
    pub label: String,
    /// None for the title of a submenu.
    pub target: Option<NavTarget>,
    pub children: Vec<NavItem>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct NavTarget {
    /// `page`, `section` or `url`.
    #[serde(rename = "type")]
    pub kind: String,
    pub page_id: String,
    pub section: String,
    pub href: String,
}

/// `GET …/assets`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AssetsAnswer {
    pub assets: Vec<Asset>,
}

/// An image of the site's library.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Asset {
    pub id: String,
    pub url: String,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub size_bytes: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PageSummary {
    pub id: String,
    /// `PAGE`, `WIKI` or `BLOG`.
    pub kind: String,
    pub slug: String,
    pub title: String,
    /// The page above it, in the wiki.
    pub parent_id: Option<String>,
    pub sort_order: i64,
    pub tags: Vec<String>,
    /// `PUBLIC`, `MEMBERS`, `ROLES` or `STAFF`.
    pub visibility: String,
    pub published_at: Option<DateTime<Utc>>,
    pub first_published_at: Option<String>,
    pub scheduled_at: Option<DateTime<Utc>>,
    pub has_unpublished_changes: bool,
    pub updated_at: String,
}

/// `GET …/comments?status=`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CommentsAnswer {
    pub comments: Vec<Comment>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Comment {
    pub id: String,
    pub author_name: String,
    pub author_avatar: Option<String>,
    pub content: String,
    /// `VISIBLE`, `PENDING` or `HIDDEN`.
    pub status: String,
    /// Why the moderation held it: `scam_link:<domain>`, `scam_text`, `toxicity:<score>`.
    pub moderation_reason: Option<String>,
    pub created_at: Option<DateTime<Utc>>,
    /// None once the page is gone.
    pub page: Option<CommentedPage>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CommentedPage {
    pub title: String,
}

/// What the member may do on the site.
#[derive(Deserialize, Default, Clone, Copy)]
#[serde(rename_all = "camelCase", default)]
pub struct Rights {
    pub manage: bool,
    pub wiki: bool,
    pub blog: bool,
    pub moderate_comments: bool,
    pub view_stats: bool,
}

/// The modules of the site the server has on.
#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub struct Modules {
    pub site: bool,
    pub site_wiki: bool,
    pub site_blog: bool,
}

/// `GET …/staff-profile`: the member's card on the team page.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct StaffProfileAnswer {
    pub profile: StaffProfile,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct StaffProfile {
    pub is_staff: bool,
    pub bio: String,
    pub hidden: bool,
}

/// `GET …/analytics?days=`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct AnalyticsAnswer {
    pub report: Report,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Report {
    pub funnel: Funnel,
    pub totals: Totals,
    pub previous: Totals,
    pub daily: Vec<Day>,
    pub pages: Vec<ReadPage>,
    pub referrers: Vec<Referrer>,
    pub devices: Vec<Device>,
}

/// Visitors, clicks on "Join", arrivals, and those still there a week later.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Funnel {
    pub visitors: i64,
    pub clickers: i64,
    pub clicks: i64,
    pub arrivals: i64,
    /// The arrivals old enough to tell whether they stayed.
    pub eligible: i64,
    pub retained: i64,
    /// Whether the arrivals can be told from the site's own invitation.
    pub attributable: bool,
    pub sources: Vec<JoinSource>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct JoinSource {
    pub source: String,
    pub clicks: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Totals {
    pub views: i64,
    pub visitors: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Day {
    pub date: String,
    pub views: i64,
    pub visitors: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ReadPage {
    pub path: String,
    pub views: i64,
    pub visitors: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Referrer {
    pub host: String,
    pub views: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Device {
    pub device: String,
    pub views: i64,
}

/// `GET …/votes`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct VotesAnswer {
    pub vote_sites: Vec<VoteSite>,
    pub top_voters: Vec<Voter>,
}

/// A ranking site where the members vote for the server.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct VoteSite {
    pub id: String,
    pub provider: String,
    pub label: String,
    pub vote_url: String,
    pub cooldown_hours: i64,
    pub enabled: bool,
    /// Whether the key that checks the votes is saved.
    pub has_key: bool,
    /// top.gg: the address and the secret to paste in its own dashboard.
    pub webhook_url: Option<String>,
    pub webhook_secret: Option<String>,
    #[serde(rename = "votes30d")]
    pub votes_30d: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Voter {
    pub votes: i64,
    pub name: String,
    pub avatar_url: Option<String>,
}

/// `GET …/forum`.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ForumAnswer {
    pub categories: Vec<ForumCategory>,
    pub recent: Vec<ForumPost>,
    pub forum_channels: Vec<ForumChannel>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ForumCategory {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub description: String,
    /// `SITE`, or `MIRROR` of a Discord forum channel.
    pub mode: String,
    pub channel_id: Option<String>,
    pub write_role_ids: Vec<String>,
    pub staff_topics_only: bool,
    pub topic_count: i64,
    pub last_post_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ForumPost {
    pub id: String,
    pub author_name: String,
    pub content: String,
    /// `discord` or `site`.
    pub source: String,
    pub created_at: Option<DateTime<Utc>>,
    pub topic: ForumTopic,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ForumTopic {
    pub id: String,
    pub title: String,
    pub pinned: bool,
    pub locked: bool,
    pub category: ForumTopicCategory,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct ForumTopicCategory {
    pub name: String,
    pub slug: String,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ForumChannel {
    pub id: String,
    pub name: String,
    pub bot_can_manage: bool,
}

/// `GET …/catalog`: the roles and the channels of the server.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CatalogAnswer {
    pub roles: Vec<CatalogRole>,
    pub channels: Vec<CatalogChannel>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogChannel {
    pub id: String,
    pub name: String,
    pub bot_can_send: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct CatalogRole {
    pub id: String,
    pub name: String,
    pub color: String,
}
