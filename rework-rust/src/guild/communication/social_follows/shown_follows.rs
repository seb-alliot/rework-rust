//! What is followed, as the dashboard reads it.
use runique::prelude::*;

use base_writing::format::iso_date;
use entities_channels::{
    github_repo_follow as github, hugging_face_follow as hugging_face,
    twitch_channel_follow as twitch, youtube_channel_follow as youtube,
};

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

pub(super) fn shown_youtube(follow: &youtube::Model) -> ShownYoutube<'_> {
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

pub(super) fn shown_twitch(follow: &twitch::Model) -> ShownTwitch<'_> {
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

pub(super) fn shown_github(follow: &github::Model) -> ShownGithub<'_> {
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownHuggingFace<'a> {
    id: &'a str,
    guild_id: &'a str,
    kind: &'a str,
    target: &'a str,
    discord_channel_id: Option<&'a str>,
    mention: Option<&'a str>,
    message: Option<&'a str>,
    last_commit_id: Option<&'a str>,
    last_created_at: Option<String>,
    created_at: String,
    updated_at: String,
}

pub(super) fn shown_hugging_face(follow: &hugging_face::Model) -> ShownHuggingFace<'_> {
    ShownHuggingFace {
        id: &follow.id,
        guild_id: &follow.guild_id,
        kind: &follow.kind,
        target: &follow.target,
        discord_channel_id: follow.discord_channel_id.as_deref(),
        mention: follow.mention.as_deref(),
        message: follow.message.as_deref(),
        last_commit_id: follow.last_commit_id.as_deref(),
        last_created_at: date(follow.last_created_at),
        created_at: iso_date(&follow.created_at),
        updated_at: iso_date(&follow.updated_at),
    }
}
