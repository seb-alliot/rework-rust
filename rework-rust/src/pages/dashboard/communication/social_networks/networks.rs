//! The networks the bot follows.
use runique::http::request::Request as Page;

use super::{PATH, follows::Follow};

/// A network and its texts: what changes from one tab to the other.
pub(super) struct Network {
    pub(super) name: &'static str,
    pub(super) tab: &'static str,
    pub(super) icon: &'static str,
    /// The logo beside its follows: Hugging Face's is an emoji.
    pub(super) logo: Option<&'static str>,
    /// Its own module, which announces what is followed.
    pub(super) announcer: Option<&'static str>,
    /// The field that names a follow: the bot finds the follow by it, so it
    /// can't change afterwards.
    pub(super) key: &'static str,
    pub(super) key_missing: &'static str,
    pub(super) key_label: &'static str,
    pub(super) key_example: &'static str,
    pub(super) key_hint: Option<&'static str>,
    pub(super) list: &'static str,
    pub(super) note: Option<&'static str>,
    pub(super) empty: &'static str,
    pub(super) new: &'static str,
    pub(super) add: &'static str,
    pub(super) saved: &'static str,
    pub(super) unfollowed: &'static str,
    pub(super) messages_title: &'static str,
    pub(super) messages_hint: &'static str,
    pub(super) messages: &'static [Message],
}

pub(super) struct Message {
    pub(super) name: &'static str,
    pub(super) label: &'static str,
    pub(super) example: &'static str,
    /// The field that turns this kind of news on, and whether a new follow has
    /// it on.
    pub(super) switch: Option<(&'static str, bool)>,
}

pub(super) const fn message(
    name: &'static str,
    label: &'static str,
    example: &'static str,
) -> Message {
    Message {
        name,
        label,
        example,
        switch: None,
    }
}

pub(super) const fn news(
    name: &'static str,
    label: &'static str,
    switch: &'static str,
    is_on: bool,
) -> Message {
    Message {
        name,
        label,
        example: "social_default_msg_ph",
        switch: Some((switch, is_on)),
    }
}

pub(super) const GITHUB: &str = "github";

pub(super) const HUGGING_FACE: &str = "huggingface";

pub(super) static NETWORKS: [Network; 4] = [
    Network {
        name: "youtube",
        tab: "sn_tab_youtube",
        icon: "video",
        logo: Some("youtube"),
        announcer: Some("YouTube"),
        key: "query",
        key_missing: "social_yt_err_query_req",
        key_label: "social_yt_query_label",
        key_example: "social_yt_query_ph",
        key_hint: None,
        list: "social_yt_list_title",
        note: None,
        empty: "social_yt_empty_title",
        new: "social_yt_form_title",
        add: "social_yt_add_btn",
        saved: "api_ok_add_youtube_follow",
        unfollowed: "social_yt_toast_deleted",
        messages_title: "social_messages_by_type",
        messages_hint: "social_msg_vars_hint",
        messages: &[
            message(
                "liveMessage",
                "social_msg_type_live",
                "social_yt_live_msg_ph",
            ),
            message(
                "videoMessage",
                "social_msg_type_video",
                "social_yt_video_msg_ph",
            ),
            message(
                "shortMessage",
                "social_msg_type_short",
                "social_yt_short_msg_ph",
            ),
        ],
    },
    Network {
        name: "twitch",
        tab: "sn_tab_twitch",
        icon: "video",
        logo: Some("twitch"),
        announcer: Some("Twitch"),
        key: "streamerName",
        key_missing: "social_twitch_err_query_req",
        key_label: "social_twitch_query_label",
        key_example: "social_twitch_query_ph",
        key_hint: None,
        list: "social_twitch_list_title",
        note: None,
        empty: "social_twitch_empty_title",
        new: "social_twitch_form_title",
        add: "social_twitch_add_btn",
        saved: "api_ok_add_twitch_follow",
        unfollowed: "social_twitch_toast_deleted",
        messages_title: "social_messages_by_type",
        messages_hint: "social_msg_vars_hint",
        messages: &[message(
            "liveMessage",
            "social_twitch_live_msg_label",
            "social_twitch_live_msg_ph",
        )],
    },
    Network {
        name: GITHUB,
        tab: "sn_tab_github",
        icon: "code",
        logo: Some("github"),
        announcer: None,
        key: "repo",
        key_missing: "social_gh_err_repo_req",
        key_label: "social_gh_repo_label",
        key_example: "social_gh_repo_ph",
        key_hint: None,
        list: "social_gh_list_title",
        note: Some("social_gh_baseline_hint"),
        empty: "social_gh_empty_title",
        new: "social_gh_form_title",
        add: "social_gh_add_btn",
        saved: "api_ok_save_github_follow",
        unfollowed: "social_gh_toast_deleted",
        messages_title: "social_gh_types_label",
        messages_hint: "social_gh_vars_hint",
        messages: &[
            news(
                "commitMessage",
                "social_gh_type_commits",
                "notifyCommits",
                true,
            ),
            news(
                "releaseMessage",
                "social_gh_type_releases",
                "notifyReleases",
                true,
            ),
            news(
                "pullRequestMessage",
                "social_gh_type_pulls",
                "notifyPullRequests",
                false,
            ),
            news(
                "issueMessage",
                "social_gh_type_issues",
                "notifyIssues",
                false,
            ),
        ],
    },
    Network {
        name: HUGGING_FACE,
        tab: "sn_tab_huggingface",
        icon: "cpu",
        logo: None,
        announcer: None,
        key: "target",
        key_missing: "social_hf_err_target_req",
        key_label: "social_hf_target_label",
        key_example: "social_hf_target_ph_repo",
        key_hint: Some("social_hf_target_hint"),
        list: "social_hf_list_title",
        note: Some("social_gh_baseline_hint"),
        empty: "social_hf_empty_title",
        new: "social_hf_form_title",
        add: "social_hf_add_btn",
        saved: "api_ok_save_huggingface_follow",
        unfollowed: "social_hf_toast_deleted",
        messages_title: "social_messages_by_type",
        messages_hint: "social_gh_vars_hint",
        messages: &[message(
            "message",
            "social_hf_message_label",
            "social_default_msg_ph",
        )],
    },
];

pub(super) const HUGGING_FACE_KINDS: [(&str, &str); 4] = [
    ("MODEL", "social_hf_kind_model"),
    ("DATASET", "social_hf_kind_dataset"),
    ("SPACE", "social_hf_kind_space"),
    ("AUTHOR", "social_hf_kind_author"),
];

/// The network of the address, the first one without any.
pub(super) fn network_in(request: &Page) -> Option<&'static Network> {
    let tab = request.get_path("tab").unwrap_or(NETWORKS[0].name);
    NETWORKS.iter().find(|network| network.name == tab)
}

impl Network {
    pub(super) fn path(&self) -> String {
        if self.name == NETWORKS[0].name {
            PATH.to_string()
        } else {
            format!("{PATH}/{}", self.name)
        }
    }

    /// The name of a follow, and its page on the network.
    pub(super) fn name_and_page(&self, follow: &Follow) -> (String, String) {
        match self.name {
            "youtube" => (
                follow.text("channelName"),
                format!(
                    "https://www.youtube.com/channel/{}",
                    follow.text("channelId")
                ),
            ),
            "twitch" => {
                let name = follow.text("streamerName");
                let page = format!("https://www.twitch.tv/{name}");
                (name, page)
            }
            GITHUB => {
                let name = follow.text("repo");
                let page = format!("https://github.com/{name}");
                (name, page)
            }
            _ => {
                let name = follow.text("target");
                let part = match follow.text("kind").as_str() {
                    "DATASET" => "datasets/",
                    "SPACE" => "spaces/",
                    _ => "",
                };
                let page = format!("https://huggingface.co/{part}{name}");
                (name, page)
            }
        }
    }
}
