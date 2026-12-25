//! `/api/dashboard/guilds/{guild_id}/social-follows`: the YouTube and Twitch
//! channels, GitHub repositories and Hugging Face accounts whose news the bot
//! posts on the server.
//!
//! Following stays with the bot: it asks each service whether the target
//! exists, with the keys only it has.
pub mod formulaires;
pub mod hugging_face_changes;
mod routes;
pub mod unfollowing;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{web::response::Failure, writing::format::iso_date},
};
use entities_channels::{
    github_repo_follow as github, hugging_face_follow as hugging_face,
    twitch_channel_follow as twitch, youtube_channel_follow as youtube,
};
use guild_core::{
    access::InGuild,
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
    journal,
};

/// The module, and its section.
const SOCIAL_NETWORKS: &str = "social_networks";

/// Where what is followed is published.
#[derive(Clone, Copy)]
enum Service {
    YouTube,
    Twitch,
    GitHub,
    HuggingFace,
}

impl Service {
    /// As the journal names it.
    fn name(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Twitch => "Twitch",
            Self::GitHub => "GitHub",
            Self::HuggingFace => "Hugging Face",
        }
    }
}

/// Refuses a server where the module is off, and who may neither manage the
/// server nor do what `may` asks of the section.
async fn enter(db: &ADb, member: &InGuild, may: fn(Rights) -> bool) -> Result<(), Failure> {
    let sections = Sections::of(db, member, SOCIAL_NETWORKS).await?;
    if member.access.can_manage_settings() || may(sections.rights(SOCIAL_NETWORKS)) {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// What follows a write: the journal, and what is kept of the server. The bot
/// doesn't tell the open pages of it.
async fn record_write(
    engine: &AEngine,
    member: &InGuild,
    service: Service,
    action: &str,
    details: &str,
) {
    let entry = journal::Entry {
        module: service.name(),
        action: &format!("{} {action}", service.name()),
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
}

#[derive(Serialize)]
pub struct ShownSocialFollows<'a> {
    pub youtube: Vec<ShownYoutube<'a>>,
    pub twitch: Vec<ShownTwitch<'a>>,
    pub github: Vec<ShownGithub<'a>>,
    pub huggingface: Vec<Value>,
}

/// `GET /social-follows`: everything the server follows, by service.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, SOCIAL_NETWORKS)
        .await?
        .rights(SOCIAL_NETWORKS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(SOCIAL_NETWORKS));
    }
    // What a server follows posts in its own channels: nothing is shared
    // inside a network.
    let guild_id = member.guild_id.as_str();
    let (youtube, twitch, github, hugging_face) = tokio::try_join!(
        youtube::Entity::find()
            .filter(youtube::Column::GuildId.eq(guild_id))
            .all(db),
        twitch::Entity::find()
            .filter(twitch::Column::GuildId.eq(guild_id))
            .all(db),
        github::Entity::find()
            .filter(github::Column::GuildId.eq(guild_id))
            .order_by_asc(github::Column::CreatedAt)
            .all(db),
        hugging_face::Entity::find()
            .filter(hugging_face::Column::GuildId.eq(guild_id))
            .order_by_asc(hugging_face::Column::CreatedAt)
            .all(db),
    )?;
    let youtube: Vec<_> = youtube.iter().map(shown_youtube).collect();
    let twitch: Vec<_> = twitch.iter().map(shown_twitch).collect();
    let github: Vec<_> = github.iter().map(shown_github).collect();
    let hugging_face: Vec<_> = hugging_face.iter().map(shown_hugging_face).collect();
    let followed = ShownSocialFollows {
        youtube,
        twitch,
        github,
        huggingface: hugging_face,
    };
    Ok(Json(followed).into_response())
}

fn date(date: Option<NaiveDateTime>) -> Option<String> {
    date.as_ref().map(iso_date)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownYoutube<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub channel_name: &'a str,
    pub discord_channel_id: Option<&'a str>,
    pub mention: Option<&'a str>,
    pub live_message: Option<&'a str>,
    pub video_message: Option<&'a str>,
    pub short_message: Option<&'a str>,
    pub last_live_id: Option<&'a str>,
    pub last_video_id: Option<&'a str>,
    pub last_short_id: Option<&'a str>,
    pub recent_video_ids: &'a [String],
    pub created_at: String,
    pub updated_at: String,
}

fn shown_youtube(follow: &youtube::Model) -> ShownYoutube<'_> {
    ShownYoutube {
        id: &follow.id,
        guild_id: &follow.guild_id,
        channel_id: &follow.channel_id,
        channel_name: &follow.channel_name,
        discord_channel_id: follow.discord_channel_id.as_deref(),
        mention: follow.mention.as_deref(),
        live_message: follow.live_message.as_deref(),
        video_message: follow.video_message.as_deref(),
        short_message: follow.short_message.as_deref(),
        last_live_id: follow.last_live_id.as_deref(),
        last_video_id: follow.last_video_id.as_deref(),
        last_short_id: follow.last_short_id.as_deref(),
        recent_video_ids: follow.recent_video_ids.as_deref().unwrap_or_default(),
        created_at: iso_date(&follow.created_at),
        updated_at: iso_date(&follow.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTwitch<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub streamer_name: &'a str,
    pub streamer_id: Option<&'a str>,
    pub discord_channel_id: Option<&'a str>,
    pub mention: Option<&'a str>,
    pub live_message: Option<&'a str>,
    pub is_live: bool,
    pub last_stream_id: Option<&'a str>,
    pub live_message_id: Option<&'a str>,
    pub live_channel_id: Option<&'a str>,
    pub live_title: Option<&'a str>,
    pub live_started_at: Option<String>,
    pub offline_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn shown_twitch(follow: &twitch::Model) -> ShownTwitch<'_> {
    ShownTwitch {
        id: &follow.id,
        guild_id: &follow.guild_id,
        streamer_name: &follow.streamer_name,
        streamer_id: follow.streamer_id.as_deref(),
        discord_channel_id: follow.discord_channel_id.as_deref(),
        mention: follow.mention.as_deref(),
        live_message: follow.live_message.as_deref(),
        is_live: follow.is_live,
        last_stream_id: follow.last_stream_id.as_deref(),
        live_message_id: follow.live_message_id.as_deref(),
        live_channel_id: follow.live_channel_id.as_deref(),
        live_title: follow.live_title.as_deref(),
        live_started_at: date(follow.live_started_at),
        offline_at: date(follow.offline_at),
        created_at: iso_date(&follow.created_at),
        updated_at: iso_date(&follow.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGithub<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub repo: &'a str,
    pub branch: Option<&'a str>,
    pub discord_channel_id: Option<&'a str>,
    pub mention: Option<&'a str>,
    pub notify_commits: bool,
    pub notify_releases: bool,
    pub notify_pull_requests: bool,
    pub notify_issues: bool,
    pub commit_message: Option<&'a str>,
    pub release_message: Option<&'a str>,
    pub pull_request_message: Option<&'a str>,
    pub issue_message: Option<&'a str>,
    pub last_commit_sha: Option<&'a str>,
    pub last_release_id: Option<&'a str>,
    pub last_pull_number: Option<i32>,
    pub last_issue_number: Option<i32>,
    pub created_at: String,
    pub updated_at: String,
}

fn shown_github(follow: &github::Model) -> ShownGithub<'_> {
    ShownGithub {
        id: &follow.id,
        guild_id: &follow.guild_id,
        repo: &follow.repo,
        branch: follow.branch.as_deref(),
        discord_channel_id: follow.discord_channel_id.as_deref(),
        mention: follow.mention.as_deref(),
        notify_commits: follow.notify_commits,
        notify_releases: follow.notify_releases,
        notify_pull_requests: follow.notify_pull_requests,
        notify_issues: follow.notify_issues,
        commit_message: follow.commit_message.as_deref(),
        release_message: follow.release_message.as_deref(),
        pull_request_message: follow.pull_request_message.as_deref(),
        issue_message: follow.issue_message.as_deref(),
        last_commit_sha: follow.last_commit_sha.as_deref(),
        last_release_id: follow.last_release_id.as_deref(),
        last_pull_number: follow.last_pull_number,
        last_issue_number: follow.last_issue_number,
        created_at: iso_date(&follow.created_at),
        updated_at: iso_date(&follow.updated_at),
    }
}

fn shown_hugging_face(follow: &hugging_face::Model) -> Value {
    json!({
        "id": follow.id,
        "guildId": follow.guild_id,
        "kind": follow.kind,
        "target": follow.target,
        "discordChannelId": follow.discord_channel_id,
        "mention": follow.mention,
        "message": follow.message,
        "lastCommitId": follow.last_commit_id,
        "lastCreatedAt": date(follow.last_created_at),
        "createdAt": iso_date(&follow.created_at),
        "updatedAt": iso_date(&follow.updated_at),
    })
}
