//! `/api/dashboard/guilds/{guild_id}/social-follows`: the YouTube and Twitch
//! channels, GitHub repositories and Hugging Face accounts whose news the bot
//! posts on the server.
//!
//! Following stays with the bot: it asks each service whether the target
//! exists, with the keys only it has.
pub mod hugging_face_changes;
pub mod unfollowing;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{format::iso_date, response::Failure},
    entities::{
        github_repo_follow as github, hugging_face_follow as hugging_face,
        twitch_channel_follow as twitch, youtube_channel_follow as youtube,
    },
    guild::{
        access::InGuild,
        features::{
            rights::Rights,
            sections::{self, Sections},
        },
        journal,
    },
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
async fn written(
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
    let youtube: Vec<Value> = youtube.iter().map(shown_youtube).collect();
    let twitch: Vec<Value> = twitch.iter().map(shown_twitch).collect();
    let github: Vec<Value> = github.iter().map(shown_github).collect();
    let hugging_face: Vec<Value> = hugging_face.iter().map(shown_hugging_face).collect();
    let followed = json!({
        "youtube": youtube,
        "twitch": twitch,
        "github": github,
        "huggingface": hugging_face,
    });
    Ok(Json(followed).into_response())
}

fn date(date: Option<NaiveDateTime>) -> Option<String> {
    date.as_ref().map(iso_date)
}

fn shown_youtube(follow: &youtube::Model) -> Value {
    json!({
        "id": follow.id,
        "guildId": follow.guild_id,
        "channelId": follow.channel_id,
        "channelName": follow.channel_name,
        "discordChannelId": follow.discord_channel_id,
        "mention": follow.mention,
        "liveMessage": follow.live_message,
        "videoMessage": follow.video_message,
        "shortMessage": follow.short_message,
        "lastLiveId": follow.last_live_id,
        "lastVideoId": follow.last_video_id,
        "lastShortId": follow.last_short_id,
        "recentVideoIds": follow.recent_video_ids.as_deref().unwrap_or_default(),
        "createdAt": iso_date(&follow.created_at),
        "updatedAt": iso_date(&follow.updated_at),
    })
}

fn shown_twitch(follow: &twitch::Model) -> Value {
    json!({
        "id": follow.id,
        "guildId": follow.guild_id,
        "streamerName": follow.streamer_name,
        "streamerId": follow.streamer_id,
        "discordChannelId": follow.discord_channel_id,
        "mention": follow.mention,
        "liveMessage": follow.live_message,
        "isLive": follow.is_live,
        "lastStreamId": follow.last_stream_id,
        "liveMessageId": follow.live_message_id,
        "liveChannelId": follow.live_channel_id,
        "liveTitle": follow.live_title,
        "liveStartedAt": date(follow.live_started_at),
        "offlineAt": date(follow.offline_at),
        "createdAt": iso_date(&follow.created_at),
        "updatedAt": iso_date(&follow.updated_at),
    })
}

fn shown_github(follow: &github::Model) -> Value {
    json!({
        "id": follow.id,
        "guildId": follow.guild_id,
        "repo": follow.repo,
        "branch": follow.branch,
        "discordChannelId": follow.discord_channel_id,
        "mention": follow.mention,
        "notifyCommits": follow.notify_commits,
        "notifyReleases": follow.notify_releases,
        "notifyPullRequests": follow.notify_pull_requests,
        "notifyIssues": follow.notify_issues,
        "commitMessage": follow.commit_message,
        "releaseMessage": follow.release_message,
        "pullRequestMessage": follow.pull_request_message,
        "issueMessage": follow.issue_message,
        "lastCommitSha": follow.last_commit_sha,
        "lastReleaseId": follow.last_release_id,
        "lastPullNumber": follow.last_pull_number,
        "lastIssueNumber": follow.last_issue_number,
        "createdAt": iso_date(&follow.created_at),
        "updatedAt": iso_date(&follow.updated_at),
    })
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
