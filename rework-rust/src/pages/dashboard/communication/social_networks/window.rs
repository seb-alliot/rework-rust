//! The window that writes what is followed.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    PATH, WINDOW,
    follows::{Follow, Known, follows_address, follows_of},
    may_manage,
    networks::{GITHUB, HUGGING_FACE, HUGGING_FACE_KINDS, Network},
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use tools::{
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

const WINDOW_TEXTS: &[&str] = &[
    "common_cancel",
    "common_close",
    "social_channel_alerts_label",
    "social_default_channel_ph",
    "social_gh_branch_label",
    "social_gh_branch_ph",
    "social_hf_kind_label",
    "social_hf_target_ph_author",
    "social_mention_label",
    "social_mention_ph",
];

/// What `pages/dashboard/communication/_social_networks_window.html` shows.
#[derive(Serialize)]
struct Window {
    form: Form,
    text: &'static Texts,
}

#[derive(Serialize)]
pub(super) struct Form {
    title: String,
    /// Where it is sent.
    address: String,
    save: String,
    /// Said once it is saved.
    saved: String,
    is_new: bool,
    pub(super) key: &'static str,
    key_value: String,
    key_label: String,
    key_example: String,
    key_hint: String,
    /// `MODEL` and the others of Hugging Face; empty elsewhere.
    kinds: Vec<SelectOption>,
    kind: String,
    channel_id: String,
    channels: Vec<Choice>,
    pub(super) mention: String,
    mentions: Vec<Choice>,
    /// Only GitHub has one.
    branch: Option<String>,
    messages_title: String,
    messages_hint: String,
    messages: Vec<MessageField>,
    /// Whether each message is turned on or off.
    has_switches: bool,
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

/// The window that writes the follow `edited`, a new one without.
pub(super) async fn show_window(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    network: &'static Network,
    edited: Option<&str>,
) -> Result<Response, Failure> {
    let asked = page_frame::load_asked(engine, &visit.member, PATH, &request.headers);
    let Some((_, state)) = asked.await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !may_manage(visit, &state) {
        let why = text("common_reason_no_permission");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    let known = Known::of(visit, network);
    let (known, follows) = tokio::join!(known, follows_of(visit, network));
    let follows = follows.unwrap_or_default();
    let follow = edited.map(|id| follows.iter().find(|follow| follow.id == id));
    if let Some(None) = follow {
        let why = text("common_error_occurred");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let address = format!("{}/save", follows_address(visit, network));
    let window = Window {
        form: known.form(address, follow.flatten()),
        text: kept_texts(WINDOW_TEXTS),
    };
    Ok(render_page(request, WINDOW, None, "window", &window))
}

impl<'a> Known<'a> {
    /// Where it is announced, whom it calls, then what is the network's own.
    pub(super) fn details(&self, follow: &Follow) -> String {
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

    /// Of a new follow without `edited`. `address`: where it is sent.
    pub(super) fn form(&self, address: String, edited: Option<&Follow>) -> Form {
        let network = self.network;
        let saved = |field: &str| edited.map(|follow| follow.text(field)).unwrap_or_default();
        let channel_id = edited.and_then(|follow| follow.discord_channel_id.clone());
        let mention = edited.and_then(Follow::mention);
        let is_hugging_face = network.name == HUGGING_FACE;
        Form {
            title: edited.map_or_else(
                || text(network.new),
                |follow| network.name_and_page(follow).0,
            ),
            address,
            saved: text(network.saved),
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
            channels: with_missing_choices(self.channels.clone(), &[&channel_id], ""),
            channel_id: channel_id.unwrap_or_default(),
            mentions: with_missing_choices(self.mentions.clone(), &[&mention], ""),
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
            has_switches: network.messages.iter().any(|news| news.switch.is_some()),
        }
    }
}
