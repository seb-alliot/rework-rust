//! `/dashboard/{guild_id}/social-networks`: the channels, streamers, repositories
//! and models whose news the bot announces. A tab for each network; the follow
//! being written is in the address (`?new=1`, `?edit={id}`).
use runique::prelude::serde_json::Value;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    prelude::*,
};

use crate::common::{format::is_discord_id, response::Failure};
use crate::guild::social_follows;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices::{self, Choice, SelectOption, keeping},
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/communication/social_networks.html";
const PATH: &str = "/social-networks";
const MODULE: &str = "social_networks";
/// What the bot keeps of a message.
const LONGEST_MESSAGE: u32 = 500;

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_edit",
    "common_error_occurred",
    "common_reason_no_permission",
    "mp_module_off_title",
    "nav_modules",
    "social_announcer_off_desc",
    "social_banner_link_text",
    "social_channel_alerts_label",
    "social_default_channel_ph",
    "social_empty_hint",
    "social_gh_branch_label",
    "social_gh_branch_ph",
    "social_hf_kind_label",
    "social_mention_label",
    "social_mention_ph",
    "social_page_desc",
    "social_page_title",
    "social_unfollow_tooltip",
];

/// A network and its texts: what changes from one tab to the other.
struct Network {
    name: &'static str,
    tab: &'static str,
    icon: &'static str,
    /// Its own module, which announces what is followed.
    announcer: Option<&'static str>,
    /// The field that names a follow: the bot finds the follow by it, so it
    /// can't change afterwards.
    key: &'static str,
    key_label: &'static str,
    key_example: &'static str,
    key_hint: Option<&'static str>,
    list: &'static str,
    note: Option<&'static str>,
    empty: &'static str,
    new: &'static str,
    add: &'static str,
    messages_title: &'static str,
    messages_hint: &'static str,
    messages: &'static [Message],
}

struct Message {
    name: &'static str,
    label: &'static str,
    example: &'static str,
    /// The field that turns this kind of news on, and whether a new follow has
    /// it on.
    switch: Option<(&'static str, bool)>,
}

const fn message(name: &'static str, label: &'static str, example: &'static str) -> Message {
    Message {
        name,
        label,
        example,
        switch: None,
    }
}

const fn news(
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

const GITHUB: &str = "github";
const HUGGING_FACE: &str = "huggingface";

const NETWORKS: [Network; 4] = [
    Network {
        name: "youtube",
        tab: "sn_tab_youtube",
        icon: "video",
        announcer: Some("YouTube"),
        key: "query",
        key_label: "social_yt_query_label",
        key_example: "social_yt_query_ph",
        key_hint: None,
        list: "social_yt_list_title",
        note: None,
        empty: "social_yt_empty_title",
        new: "social_yt_form_title",
        add: "social_yt_add_btn",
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
        announcer: Some("Twitch"),
        key: "streamerName",
        key_label: "social_twitch_query_label",
        key_example: "social_twitch_query_ph",
        key_hint: None,
        list: "social_twitch_list_title",
        note: None,
        empty: "social_twitch_empty_title",
        new: "social_twitch_form_title",
        add: "social_twitch_add_btn",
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
        announcer: None,
        key: "repo",
        key_label: "social_gh_repo_label",
        key_example: "social_gh_repo_ph",
        key_hint: None,
        list: "social_gh_list_title",
        note: Some("social_gh_baseline_hint"),
        empty: "social_gh_empty_title",
        new: "social_gh_form_title",
        add: "social_gh_add_btn",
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
        announcer: None,
        key: "target",
        key_label: "social_hf_target_label",
        key_example: "social_hf_target_ph_repo",
        key_hint: Some("social_hf_target_hint"),
        list: "social_hf_list_title",
        note: Some("social_gh_baseline_hint"),
        empty: "social_hf_empty_title",
        new: "social_hf_form_title",
        add: "social_hf_add_btn",
        messages_title: "social_messages_by_type",
        messages_hint: "social_gh_vars_hint",
        messages: &[message(
            "message",
            "social_hf_message_label",
            "social_default_msg_ph",
        )],
    },
];

const HUGGING_FACE_KINDS: [(&str, &str); 4] = [
    ("MODEL", "social_hf_kind_model"),
    ("DATASET", "social_hf_kind_dataset"),
    ("SPACE", "social_hf_kind_space"),
    ("AUTHOR", "social_hf_kind_author"),
];

#[derive(Deserialize)]
pub struct Tab {
    tab: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    edit: Option<String>,
}

/// What a network's follows have in common; `rest` holds the others, by the
/// name the bot gives them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Follow {
    id: String,
    discord_channel_id: Option<String>,
    mention: Option<String>,
    #[serde(flatten)]
    rest: HashMap<String, Value>,
}

/// What `pages/dashboard/communication/social_networks.html` shows.
#[derive(Serialize)]
struct SocialPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    /// Said when the module that announces this network is off.
    announcer_off: Option<String>,
    may_manage: bool,
    address: String,
    api: String,
    /// `None` when the bot doesn't answer.
    list: Option<List>,
    form: Option<Form>,
    text: Texts,
}

#[derive(Serialize)]
struct List {
    title: String,
    note: Option<String>,
    empty: String,
    new: String,
    icon: &'static str,
    follows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    href: String,
    details: String,
    /// Only Twitch says it.
    live: Option<Live>,
}

#[derive(Serialize)]
struct Live {
    is_on: bool,
    label: String,
}

#[derive(Serialize)]
struct Form {
    title: String,
    save: String,
    is_new: bool,
    key: &'static str,
    key_value: String,
    key_label: String,
    key_example: String,
    key_hint: String,
    /// `MODEL` and the others of Hugging Face; empty elsewhere.
    kinds: Vec<SelectOption>,
    kind: String,
    channel_id: String,
    channels: Vec<Choice>,
    mention: String,
    mentions: Vec<Choice>,
    /// Only GitHub has one.
    branch: Option<String>,
    messages_title: String,
    messages_hint: String,
    messages: Vec<MessageField>,
    /// The fields left empty, for the bot's own message.
    may_be_empty: String,
    longest: u32,
}

#[derive(Serialize)]
struct MessageField {
    name: &'static str,
    label: String,
    example: String,
    value: String,
    switch: Option<Switch>,
}

#[derive(Serialize)]
struct Switch {
    name: &'static str,
    is_on: bool,
}

pub async fn social_networks(
    Extension(engine): Extension<AEngine>,
    tab: Result<Path<Tab>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let tab = tab.ok().and_then(|Path(Tab { tab })| tab);
    let tab = tab.as_deref().unwrap_or(NETWORKS[0].name);
    let Some(network) = NETWORKS.iter().find(|network| network.name == tab) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let Query(asked) = asked.unwrap_or_default();
    let (shell, follows, channels, roles) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        read_answer::<HashMap<String, Vec<Follow>>>(social_follows::read(
            visit.engine(),
            visit.member.clone()
        )),
        form_choices::writable_channels(&visit),
        form_choices::roles(&visit),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let follows = follows.map(|mut follows| follows.remove(network.name).unwrap_or_default());
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let known = Known {
        network,
        channels: channels.unwrap_or_default(),
        mentions: mentions(roles.unwrap_or_default()),
    };
    let edited = asked
        .edit
        .as_deref()
        .and_then(|edited| follows.iter().flatten().find(|follow| follow.id == edited));
    let writes = may_manage && follows.is_some() && (edited.is_some() || asked.new.is_some());
    let page = SocialPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: NETWORKS
            .iter()
            .map(|each| PageTab {
                label: text(each.tab),
                icon: each.icon,
                href: link_to(id, &each.path()),
                active: each.name == network.name,
            })
            .collect(),
        announcer_off: network
            .announcer
            .filter(|_| state.is_off(network.name))
            .map(|name| text_with("social_announcer_off_title", &[("network", name)])),
        may_manage,
        address: link_to(id, &network.path()),
        api: format!("/api/dashboard/guilds/{id}/social-follows/{}", network.name),
        form: writes.then(|| known.form(edited)),
        list: follows.as_deref().map(|follows| known.list(follows)),
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "social", &page).await)
}

impl Network {
    fn path(&self) -> String {
        if self.name == NETWORKS[0].name {
            PATH.to_string()
        } else {
            format!("{PATH}/{}", self.name)
        }
    }

    /// The name of a follow, and its page on the network.
    fn name_and_page(&self, follow: &Follow) -> (String, String) {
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

impl Follow {
    fn text(&self, field: &str) -> String {
        self.rest
            .get(field)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    fn is_on(&self, field: &str) -> bool {
        self.rest
            .get(field)
            .and_then(Value::as_bool)
            .unwrap_or_default()
    }

    /// As Discord writes it; the oldest follows hold only the role's id.
    fn mention(&self) -> Option<String> {
        let mention = self.mention.as_deref()?.trim();
        if is_discord_id(mention) {
            return Some(role_mention(mention));
        }
        (!mention.is_empty()).then(|| mention.to_string())
    }
}

fn role_mention(id: &str) -> String {
    format!("<@&{id}>")
}

/// Whom an announcement can call, by what the bot writes to call them.
fn mentions(roles: Vec<Choice>) -> Vec<Choice> {
    let everyone = ["@everyone", "@here"].map(|name| Choice {
        id: name.to_string(),
        name: name.to_string(),
    });
    let roles = roles.into_iter().map(|role| Choice {
        id: role_mention(&role.id),
        name: role.name,
    });
    everyone.into_iter().chain(roles).collect()
}

/// The network shown, and what Discord says of the server.
struct Known<'a> {
    network: &'a Network,
    channels: Vec<Choice>,
    mentions: Vec<Choice>,
}

impl Known<'_> {
    fn list(&self, follows: &[Follow]) -> List {
        let network = self.network;
        List {
            title: text_with(network.list, &[("n", &follows.len().to_string())]),
            note: network.note.map(text),
            empty: text(network.empty),
            new: text(network.new),
            icon: network.icon,
            follows: follows.iter().map(|follow| self.row(follow)).collect(),
        }
    }

    fn row(&self, follow: &Follow) -> Row {
        let (name, href) = self.network.name_and_page(follow);
        Row {
            id: follow.id.clone(),
            name,
            href,
            details: self.details(follow),
            live: (self.network.name == "twitch").then(|| {
                let is_on = follow.is_on("isLive");
                Live {
                    is_on,
                    label: text(if is_on {
                        "social_status_live"
                    } else {
                        "social_status_offline"
                    }),
                }
            }),
        }
    }

    /// Where it is announced, whom it calls, then what is the network's own.
    fn details(&self, follow: &Follow) -> String {
        let name_in = |choices: &[Choice], id: Option<&str>| {
            let choice = choices.iter().find(|choice| Some(choice.id.as_str()) == id);
            choice.map(|choice| choice.name.clone())
        };
        let kind = follow.text("kind");
        let kind = HUGGING_FACE_KINDS
            .into_iter()
            .find(|(value, _)| *value == kind)
            .map(|(_, label)| text(label));
        let channel = name_in(&self.channels, follow.discord_channel_id.as_deref())
            .unwrap_or_else(|| text("social_default_channel_short_ph"));
        let mut parts = vec![
            kind,
            Some(channel),
            name_in(&self.mentions, follow.mention().as_deref()),
        ];
        if self.network.name == GITHUB {
            let branch = follow.text("branch");
            parts.push(Some(if branch.is_empty() {
                text("social_gh_default_branch")
            } else {
                branch
            }));
            let news: Vec<_> = self
                .network
                .messages
                .iter()
                .filter(|news| news.switch.is_some_and(|(name, _)| follow.is_on(name)))
                .map(|news| text(news.label))
                .collect();
            parts.push((!news.is_empty()).then(|| news.join(", ")));
        }
        parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }

    /// Of a new follow without `edited`.
    fn form(&self, edited: Option<&Follow>) -> Form {
        let network = self.network;
        let saved = |field: &str| edited.map(|follow| follow.text(field)).unwrap_or_default();
        let channel_id = edited.and_then(|follow| follow.discord_channel_id.clone());
        let mention = edited.and_then(Follow::mention);
        let is_hugging_face = network.name == HUGGING_FACE;
        let mut empty: Vec<_> = network
            .messages
            .iter()
            .map(|message| message.name)
            .collect();
        empty.extend(["discordChannelId", "mention"]);
        if network.name == GITHUB {
            empty.push("branch");
        }
        Form {
            title: edited.map_or_else(
                || text(network.new),
                |follow| network.name_and_page(follow).0,
            ),
            save: text(if edited.is_some() {
                "common_save"
            } else {
                network.add
            }),
            is_new: edited.is_none(),
            key: network.key,
            // The bot looks a YouTube channel up by its id too.
            key_value: match (network.name, edited) {
                ("youtube", Some(follow)) => follow.text("channelId"),
                _ => saved(network.key),
            },
            key_label: text(network.key_label),
            key_example: text(network.key_example),
            key_hint: network.key_hint.map(text).unwrap_or_default(),
            kinds: HUGGING_FACE_KINDS
                .into_iter()
                .filter(|_| is_hugging_face)
                .map(|(value, label)| SelectOption {
                    value: value.to_string(),
                    label: text(label),
                    picked: false,
                })
                .collect(),
            kind: match edited {
                Some(_) => saved("kind"),
                None => HUGGING_FACE_KINDS[0].0.to_string(),
            },
            channels: keeping(self.channels.clone(), &[&channel_id], ""),
            channel_id: channel_id.unwrap_or_default(),
            mentions: keeping(self.mentions.clone(), &[&mention], ""),
            mention: mention.unwrap_or_default(),
            branch: (network.name == GITHUB).then(|| saved("branch")),
            messages_title: text(network.messages_title),
            messages_hint: text(network.messages_hint),
            messages: network
                .messages
                .iter()
                .map(|message| MessageField {
                    name: message.name,
                    label: text(message.label),
                    example: text(message.example),
                    value: saved(message.name),
                    switch: message.switch.map(|(name, is_usual)| Switch {
                        name,
                        is_on: edited.map_or(is_usual, |follow| follow.is_on(name)),
                    }),
                })
                .collect(),
            may_be_empty: empty.join(" "),
            longest: LONGEST_MESSAGE,
        }
    }
}
