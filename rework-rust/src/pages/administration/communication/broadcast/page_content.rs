//! What the page shows of what is asked.
use std::{borrow::Cow, collections::BTreeMap};

use runique::{prelude::*, translation::t};

use super::{
    COMPOSE, VIEWS, channels,
    page_texts::{SAID, TEXTS},
};
use crate::broadcast::{
    answers::{BotEmoji, Draft, Log, Media, SavedTemplate, Server, Servers},
    channels::{Channels, Choice},
    followed::Followed,
    history::{History, Report},
    library::{Emoji, Library, Templates},
};
use tools::{
    page::{filter_links::CountedFilter, page_links::query_of},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, number, text, text_with},
    },
};

/// What an announcement starts with. It is sent as it is: in the language of the
/// channel it goes to, or, for the button that has a single text, in the one of
/// the page.
#[derive(Serialize)]
struct Usual {
    title: &'static str,
    footer: &'static str,
    title_en: &'static str,
    footer_en: &'static str,
    color: &'static str,
    feedback_label: Cow<'static, str>,
}

fn usual() -> Usual {
    Usual {
        title: "📢 Annonce Globale Kotbo",
        footer: "Système d'annonce globale Kotbo",
        title_en: "📢 Kotbo Global Announcement",
        footer_en: "Kotbo global announcement system",
        color: "#5865F2",
        feedback_label: t("api.broadcast_feedback_label"),
    }
}

/// What Discord takes in the card of a message, and the bot in a poll.
#[derive(Serialize)]
struct Limits {
    title: usize,
    message: usize,
    footer: usize,
    option: usize,
    fewest_options: usize,
    most_options: usize,
    /// Of a picture, in megabytes.
    picture: usize,
}

const LIMITS: Limits = Limits {
    title: 256,
    message: 4000,
    footer: 2048,
    option: 80,
    fewest_options: 2,
    most_options: 5,
    picture: 8,
};

/// The colours of the picker; those with a text of ours are translated.
const COLOURS: [(&str, &str); 7] = [
    ("#5865F2", "Discord"),
    ("#57F287", "us_sound_type_success"),
    ("#FEE75C", "cns_bc_color_warning"),
    ("#ED4245", "aegis_did_ALERT"),
    ("#EB459E", "Kotbo"),
    ("#00B0F4", "us_sound_type_info"),
    ("#2B2D31", "nav_theme_dark_short"),
];

const BRANDS: [&str; 2] = ["Discord", "Kotbo"];

/// What `pages/administration/broadcast.html` shows.
#[derive(Serialize)]
pub(super) struct BroadcastPage {
    view: &'static str,
    views: Vec<CountedFilter>,
    known: Known,
    usual: Usual,
    limits: Limits,
    /// `PNG, JPEG, GIF, WEBP - 8 Mo max`
    picture_kinds: String,
    colours: Vec<Colour>,
    library: Library,
    pub(super) templates: Templates,
    pub(super) emojis: Vec<Emoji>,
    pub(super) channels: Channels,
    followed: Followed,
    history: History,
    report: Option<Report>,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Colour {
    hex: &'static str,
    name: String,
}

/// What the draft depends on, read again by the scripts with the live parts.
#[derive(Serialize)]
struct Known {
    has_source: bool,
    servers: usize,
    /// Why the source isn't known.
    failure: Option<String>,
    /// The announcement channels of each server.
    followable: BTreeMap<String, Vec<Choice>>,
    /// What the editor may take back, by the id of its announcement or template.
    drafts: BTreeMap<String, Draft>,
}

/// What was read; the error is what to say instead.
pub(super) struct Answers {
    pub(super) logs: Result<Vec<Log>, String>,
    pub(super) servers: Result<Servers, String>,
    pub(super) pictures: Result<Media, String>,
    pub(super) saved: Result<Vec<SavedTemplate>, String>,
    pub(super) emojis: Vec<BotEmoji>,
}

impl Answers {
    pub(super) fn server(&self, id: &str) -> Option<&Server> {
        let read = self.servers.as_ref().ok()?;
        read.guilds.iter().find(|server| server.id == id)
    }
}

impl Known {
    pub(super) fn of(
        servers: &Servers,
        failure: Option<String>,
        logs: Vec<Log>,
        saved: Vec<SavedTemplate>,
    ) -> Self {
        let sent = logs.into_iter().map(|log| (log.id, log.draft));
        let kept = saved
            .into_iter()
            .map(|template| (template.id, template.draft));
        Self {
            has_source: servers.source_channel.is_some(),
            servers: servers.guilds.len(),
            failure,
            followable: channels::followable(&servers.guilds),
            drafts: sent.chain(kept).collect(),
        }
    }
}

impl BroadcastPage {
    pub(super) fn of(
        answers: Answers,
        report: Option<Report>,
        followed: Followed,
        asked: &str,
    ) -> Self {
        let (servers, unread) = match answers.servers {
            Ok(read) => (read, None),
            Err(why) => (Servers::default(), Some(why)),
        };
        let library = Library::of(answers.pictures);
        let templates = Templates::of(&answers.saved);
        let channels = Channels::of(&servers, unread.clone());
        let history = History::of(&answers.logs);
        let logs = answers.logs.unwrap_or_default();
        let saved = answers.saved.unwrap_or_default();
        let known = Known::of(&servers, unread, logs, saved);

        let view = VIEWS.iter().map(|(id, _)| *id).find(|id| *id == asked);
        let view = view.unwrap_or(COMPOSE);
        let count_of = |id: &str| match id {
            "media" => Some(library.count()),
            "templates" => Some(templates.count()),
            "channels" => Some(channels.to_set_up()),
            "history" => Some(history.scheduled()),
            _ => None,
        };
        let views = VIEWS
            .iter()
            .map(|&(id, label)| CountedFilter {
                label: text(label),
                href: query_of(&[("tab", id)]),
                active: id == view,
                count: count_of(id).map(|count| number(count as i64)),
            })
            .collect();
        let colours = COLOURS
            .iter()
            .map(|&(hex, name)| Colour {
                hex,
                name: if BRANDS.contains(&name) {
                    name.to_string()
                } else {
                    text(name)
                },
            })
            .collect();
        Self {
            view,
            views,
            known,
            usual: usual(),
            limits: LIMITS,
            picture_kinds: text_with("cns_bc_img_kinds", &[("n", &LIMITS.picture.to_string())]),
            colours,
            library,
            templates,
            emojis: answers.emojis.into_iter().map(Emoji::of).collect(),
            channels,
            followed,
            history,
            report,
            said: kept_texts(SAID),
            text: kept_texts(TEXTS),
        }
    }
}
