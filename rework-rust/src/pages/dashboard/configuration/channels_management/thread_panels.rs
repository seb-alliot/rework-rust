//! The messages whose buttons open a thread: one form for a panel, whose buttons
//! have a form of their own. The address says which one is edited (`?panel=`).
use runique::prelude::{
    serde_json::{Map, Value, from_value, json},
    *,
};

use super::{
    Asked, Tab,
    auto_threads::{Addresses, Picker, archives, draft_options, listed, picked},
    choice_cards::{Card, Described, cards},
    rows::{RowState, Which},
    thread_drafts::with_settings,
};
use crate::{
    formulaires::channels_management::{BUTTON_LIMITS, ButtonLimits, SLOW_MODES},
    guild::{
        access::Own,
        channels::{
            thread_drafts::{self, Draft, Making},
            thread_panels::{buttons, overview},
        },
    },
    pages::dashboard::shared::{
        form_choices::{self, Choice, SelectOption, channel_name, keeping},
        member_visit::Visit,
        page_links::link_to,
        route_answers::read_answer,
        translated_texts::{number, text, text_with},
    },
};

/// The limits of the bot (`packages/shared/src/threadPanel`).
#[derive(Serialize)]
struct Limits {
    name: u32,
    title: u32,
    description: u32,
    buttons: u32,
}

const LIMITS: Limits = Limits {
    name: 80,
    title: 256,
    description: 2000,
    buttons: 10,
};

const TARGETS: [Described; 3] = [
    ("public", "tp_target_public", &["tp_target_public_hint"]),
    ("private", "tp_target_private", &["tp_target_private_hint"]),
    ("forum", "tp_target_forum", &["tp_target_forum_hint"]),
];
const STYLES: [(&str, &str); 4] = [
    ("primary", "tp_style_primary"),
    ("secondary", "tp_style_secondary"),
    ("success", "tp_style_success"),
    ("danger", "tp_style_danger"),
];
const NAME_MARKS: &str = "{title} {user} {username} {count} {date}";
const MESSAGE_MARKS: &str = "{user} {title} {answers} {count}";

/// `/auto-thread/panels`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    panels: Vec<Panel>,
    forums: Vec<Forum>,
}

#[derive(Deserialize)]
struct Forum {
    id: String,
    name: String,
    tags: Vec<Tag>,
}

#[derive(Deserialize)]
struct Tag {
    id: String,
    name: String,
    emoji: Option<String>,
}

/// Read as the bot writes them; the template takes them by their Rust names.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all(deserialize = "camelCase"))]
struct Panel {
    id: Option<String>,
    /// Not saved yet: `id` is the one of its draft.
    #[serde(skip_deserializing)]
    is_draft: bool,
    channel_id: Option<String>,
    name: String,
    enabled: bool,
    title: String,
    description: String,
    color: String,
    image_url: Option<String>,
    log_channel_id: Option<String>,
    buttons: Vec<Button>,
    /// `None` until it is published.
    message_id: Option<String>,
    #[serde(default)]
    stats: Stats,
}

impl Panel {
    fn drafted(draft: Draft) -> Option<Self> {
        let usual = Map::from_iter([
            ("name".to_string(), json!("")),
            ("enabled".to_string(), json!(true)),
            ("title".to_string(), json!("")),
            ("description".to_string(), json!("")),
            ("color".to_string(), json!("#5865f2")),
            ("buttons".to_string(), json!([])),
        ]);
        let panel: Self = with_settings(usual, &draft)?;
        Some(Self {
            id: Some(draft.id),
            is_draft: true,
            buttons: draft.rows.into_iter().map(Button::drafted).collect(),
            ..panel
        })
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct Stats {
    total: i64,
    open: i64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
struct Button {
    id: String,
    label: String,
    emoji: Option<String>,
    style: String,
    target: String,
    target_channel_id: Option<String>,
    title_label: String,
    title_placeholder: String,
    fields: Vec<Question>,
    name_template: String,
    starter_message: String,
    archive_minutes: i64,
    slowmode_seconds: i64,
    max_open_per_member: i64,
    cooldown_seconds: i64,
    allowed_role_ids: Vec<String>,
    mention_role_ids: Vec<String>,
    forum_tag_ids: Vec<String>,
    forum_choice_tag_ids: Vec<String>,
    resolved_tag_id: Option<String>,
    join_requests: bool,
    claim_after_days: i64,
}

/// `defaultThreadPanelButton`.
impl Default for Button {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: text("tp_default_button"),
            emoji: None,
            style: "primary".to_string(),
            target: "public".to_string(),
            target_channel_id: None,
            title_label: text("tp_default_title_label"),
            title_placeholder: String::new(),
            fields: Vec::new(),
            name_template: "{title}".to_string(),
            starter_message: String::new(),
            archive_minutes: 1440,
            slowmode_seconds: 0,
            max_open_per_member: 0,
            cooldown_seconds: 0,
            allowed_role_ids: Vec::new(),
            mention_role_ids: Vec::new(),
            forum_tag_ids: Vec::new(),
            forum_choice_tag_ids: Vec::new(),
            resolved_tag_id: None,
            join_requests: false,
            claim_after_days: 0,
        }
    }
}

impl Button {
    /// One that may still be written.
    fn drafted(row: Value) -> Self {
        let id = row["id"].as_str().unwrap_or_default().to_string();
        let button: Self = from_value(row).unwrap_or_default();
        Self { id, ..button }
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default, rename_all(deserialize = "camelCase"))]
struct Question {
    id: String,
    label: String,
    placeholder: String,
    style: String,
    required: bool,
    max_length: i64,
}

impl Default for Question {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            placeholder: String::new(),
            style: "paragraph".to_string(),
            required: false,
            max_length: 1000,
        }
    }
}

#[derive(Serialize)]
pub struct ThreadPanels {
    /// Where a new one is started, unless too many already are.
    new: String,
    is_full: bool,
    picker: Picker,
    /// `None` when the server has none yet.
    edited: Option<Edited>,
}

/// The panel that is edited, with what its buttons pick from.
#[derive(Serialize)]
pub struct Edited {
    settings: Panel,
    status: String,
    /// Where all of them are changed, and what follows: the one shown.
    list: String,
    shown: String,
    delete_text: String,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    forums: Vec<Choice>,
    /// The tags of each forum, by its id.
    tags: Vec<ForumTags>,
    /// The new ones of a saved panel, which aren't in it yet, are in their place.
    buttons: Vec<ButtonForm>,
    /// Whether they aren't those it was last saved with.
    has_changed_rows: bool,
    /// Where one more comes from, and where they are changed.
    buttons_at: String,
    too_many_buttons: String,
    /// Whether too many new ones already are drafts.
    has_all_drafts: bool,
    name_hint: String,
    message_hint: String,
    /// The number of the next thread.
    next: i64,
    limits: Limits,
    button_limits: ButtonLimits,
}

#[derive(Serialize)]
struct ForumTags {
    id: String,
    tags: Vec<Choice>,
}

/// A button, in a form of its own.
#[derive(Serialize)]
pub struct ButtonForm {
    state: RowState,
    settings: Button,
    questions: Vec<QuestionForm>,
    /// Where one more question comes from, and where they are changed.
    questions_at: String,
    styles: Vec<SelectOption>,
    targets: Vec<Card>,
    archives: Vec<SelectOption>,
    slow_modes: Vec<SelectOption>,
    cooldown_minutes: i64,
    tags: Vec<Choice>,
    has_forum: bool,
}

/// A question of a button, in a form of its own.
#[derive(Serialize)]
pub struct QuestionForm {
    state: RowState,
    /// The id of its button.
    button: String,
    settings: Question,
}

pub async fn load(visit: &Visit, here: &str, asked: &Asked) -> Option<ThreadPanels> {
    let Extension(engine) = visit.engine();
    let (answer, channels, roles, drafts, added) = tokio::join!(
        read_answer::<Answer>(overview::read(visit.engine(), Own(visit.member.clone()))),
        form_choices::text_channels(visit),
        form_choices::roles(visit),
        thread_drafts::all(&engine, &visit.member, Making::Panel),
        thread_drafts::all(&engine, &visit.member, Making::Button),
    );
    let Answer { panels, forums } = answer?;
    let drafts = drafts.ok()?.into_iter().filter_map(Panel::drafted);
    let drafts: Vec<Panel> = drafts.collect();
    // Those of a panel that was removed would hold a place nobody sees.
    let (added, lost): (Vec<Draft>, Vec<Draft>) = added
        .ok()?
        .into_iter()
        .partition(|draft| panels.iter().any(|panel| panel.id == draft.panel_id));
    for draft in lost {
        let forgotten = thread_drafts::forget(&engine, &visit.member, Making::Button, &draft.id);
        forgotten.await.ok()?;
    }
    let has_all_drafts = added.len() >= thread_drafts::MOST;
    let listed_ones = || panels.iter().chain(&drafts);
    let saved: Vec<_> = listed_ones()
        .flat_map(|panel| [&panel.channel_id, &panel.log_channel_id])
        .collect();
    let channels = keeping(channels.unwrap_or_default(), &saved, "");
    // The last one started comes back first, unless another one is asked for.
    let mut edited = listed_ones()
        .find(|panel| panel.id == asked.panel)
        .or(drafts.last())
        .or(panels.first())
        .cloned();
    let mut has_changed_rows = false;
    if let Some(panel) = edited.as_mut().filter(|panel| !panel.is_draft) {
        let id = panel.id.as_deref().unwrap_or_default();
        has_changed_rows = buttons::have_changed(&engine, &visit.member, id)
            .await
            .ok()?;
        let added = added.into_iter().filter(|draft| draft.panel_id == panel.id);
        for draft in added {
            let ids = panel.buttons.iter().map(|button| button.id.clone());
            let at = draft.place_among(&ids.collect::<Vec<_>>());
            let new = draft.rows.into_iter().map(Button::drafted);
            panel.buttons.splice(at..at, new);
        }
    }
    let at = Addresses {
        here,
        name: "panel",
        other: ("config", asked.config.as_deref()),
    };
    let mut options: Vec<SelectOption> = panels
        .iter()
        .map(|panel| SelectOption {
            value: panel.id.clone().unwrap_or_default(),
            label: listed(&panel.channel_id, &panel.name, panel.enabled, &channels),
            picked: edited.as_ref().is_some_and(|edited| edited.id == panel.id),
        })
        .collect();
    let named = drafts.iter().map(|draft| (&draft.id, &draft.name));
    let shown = edited.as_ref().and_then(|edited| edited.id.as_deref());
    options.extend(draft_options("tp_new_panel", named, shown));
    Some(ThreadPanels {
        is_full: drafts.len() >= thread_drafts::MOST,
        new: at.start(
            "panels",
            edited
                .as_ref()
                .and_then(|edited| edited.channel_id.as_deref()),
        ),
        picker: at.picker(options),
        edited: edited.map(|edited| Edited {
            has_all_drafts: has_all_drafts && !edited.is_draft,
            has_changed_rows,
            ..Edited::of(edited, forums, channels, roles.unwrap_or_default(), &at)
        }),
    })
}

/// What to say once the panel `id` is published.
pub async fn published(visit: &Visit, id: &str) -> String {
    let (answer, channels) = tokio::join!(
        read_answer::<Answer>(overview::read(visit.engine(), Own(visit.member.clone()))),
        form_choices::text_channels(visit),
    );
    let mut panels = answer.map(|answer| answer.panels).into_iter().flatten();
    let channel = panels
        .find(|panel| panel.id.as_deref() == Some(id))
        .and_then(|panel| panel.channel_id)
        .map(|id| channel_name(&id, &channels.unwrap_or_default()))
        .unwrap_or_default();
    text_with("tp_published", &[("channel", &channel)])
}

impl Edited {
    fn of(
        settings: Panel,
        forums: Vec<Forum>,
        channels: Vec<Choice>,
        roles: Vec<Choice>,
        at: &Addresses,
    ) -> Self {
        let buttons_at = buttons_list(at.here, settings.id.as_deref().unwrap_or_default());
        let tags: Vec<ForumTags> = forums
            .iter()
            .map(|forum| ForumTags {
                id: forum.id.clone(),
                tags: forum.tags.iter().map(Tag::choice).collect(),
            })
            .collect();
        let targets = |is_forum: bool| -> Vec<&Option<String>> {
            let buttons = settings.buttons.iter();
            buttons
                .filter(|button| (button.target == "forum") == is_forum)
                .map(|button| &button.target_channel_id)
                .collect()
        };
        let channels = keeping(channels, &targets(false), "");
        let forums = keeping(
            forums
                .into_iter()
                .map(|forum| Choice {
                    id: forum.id,
                    name: format!("💬 {}", forum.name),
                })
                .collect(),
            &targets(true),
            "",
        );
        let role_ids: Vec<_> = settings
            .buttons
            .iter()
            .flat_map(|button| {
                button
                    .allowed_role_ids
                    .iter()
                    .chain(&button.mention_role_ids)
            })
            .cloned()
            .map(Some)
            .collect();
        let channel = settings
            .channel_id
            .as_deref()
            .map(|id| channel_name(id, &channels))
            .unwrap_or_default();
        Self {
            status: status(&settings, &channel),
            list: format!("{}/panels", at.here),
            shown: at.shown(settings.id.as_deref()),
            delete_text: format!(
                "{}\n\n{}",
                text("tp_delete_title"),
                text_with("tp_delete_desc", &[("name", &settings.name)])
            ),
            roles: keeping(roles, &role_ids.iter().collect::<Vec<_>>(), ""),
            buttons: settings
                .buttons
                .iter()
                .map(|button| {
                    let state = RowState::of(&buttons_at, &button.id);
                    ButtonForm::of(state, button.clone(), &tags)
                })
                .collect(),
            has_changed_rows: false,
            buttons_at,
            too_many_buttons: text_with(
                "tp_err_buttons_too_many",
                &[("max", &LIMITS.buttons.to_string())],
            ),
            has_all_drafts: false,
            name_hint: text_with("tp_placeholders", &[("list", NAME_MARKS)]),
            message_hint: text_with("tp_placeholders", &[("list", MESSAGE_MARKS)]),
            next: settings.stats.total + 1,
            limits: LIMITS,
            button_limits: BUTTON_LIMITS,
            channels,
            forums,
            tags,
            settings,
        }
    }
}

impl Tag {
    fn choice(&self) -> Choice {
        Choice {
            id: self.id.clone(),
            name: match &self.emoji {
                Some(emoji) => format!("{emoji} {}", self.name),
                None => self.name.clone(),
            },
        }
    }
}

impl ButtonForm {
    fn of(state: RowState, settings: Button, tags: &[ForumTags]) -> Self {
        let questions_at = format!("{}/questions", state.address());
        let forum = tags
            .iter()
            .find(|forum| settings.target_channel_id.as_ref() == Some(&forum.id));
        let saved: Vec<_> = settings
            .forum_tag_ids
            .iter()
            .chain(&settings.forum_choice_tag_ids)
            .chain(&settings.resolved_tag_id)
            .cloned()
            .map(Some)
            .collect();
        Self {
            styles: picked(&STYLES, &settings.style),
            targets: cards(&TARGETS),
            archives: archives(settings.archive_minutes),
            slow_modes: SLOW_MODES
                .iter()
                .map(|seconds| SelectOption {
                    value: seconds.to_string(),
                    label: slow_mode(*seconds),
                    picked: *seconds == settings.slowmode_seconds,
                })
                .collect(),
            cooldown_minutes: (settings.cooldown_seconds as f64 / 60.0).round() as i64,
            has_forum: forum.is_some(),
            tags: keeping(
                forum.map(|forum| forum.tags.clone()).unwrap_or_default(),
                &saved.iter().collect::<Vec<_>>(),
                "",
            ),
            questions: QuestionForm::all(&settings.fields, &questions_at, state.key()),
            questions_at,
            state,
            settings,
        }
    }
}

impl QuestionForm {
    fn all(questions: &[Question], list: &str, button: &str) -> Vec<Self> {
        let questions = questions.iter().map(|question| Self {
            state: RowState::of(list, &question.id),
            button: button.to_string(),
            settings: question.clone(),
        });
        questions.collect()
    }
}

/// Where the buttons of the panel `id` are changed.
pub fn buttons_address(visit: &Visit, id: &str) -> String {
    let here = link_to(visit.guild_id(), &Tab::AutoThread.path());
    buttons_list(&here, id)
}

fn buttons_list(here: &str, id: &str) -> String {
    format!("{here}/panels/{}/buttons", urlencoding::encode(id))
}

/// The same for the questions of the button `id` of the list `buttons`.
pub fn questions_address(buttons: &str, id: &str) -> String {
    format!("{buttons}/{}/questions", urlencoding::encode(id))
}

/// What a panel starts with, and what another one starts as.
pub fn usual_button() -> Value {
    json!({
        "label": text("tp_default_button"),
        "titleLabel": text("tp_default_title_label"),
    })
}

/// The button to draw.
pub enum Shown {
    /// The one that has this id, saved or not.
    Saved(String),
    /// The one sent, refused.
    Sent(Value, RowState),
}

/// A button of the panel `panel_id`, and what it is drawn with.
pub async fn one_button(
    visit: &Visit,
    panel_id: &str,
    shown: Shown,
) -> Option<(ButtonForm, Edited)> {
    let here = link_to(visit.guild_id(), &Tab::AutoThread.path());
    let asked = Asked {
        panel: Some(panel_id.to_string()),
        ..Asked::default()
    };
    let mut edited = load(visit, &here, &asked).await?.edited?;
    // Without this one, the first is opened.
    if edited.settings.id.as_deref() != Some(panel_id) {
        return None;
    }
    let button = match shown {
        Shown::Saved(id) => {
            let mut buttons = edited.buttons.iter();
            let at = buttons.position(|button| button.settings.id == id)?;
            edited.buttons.swap_remove(at)
        }
        Shown::Sent(row, state) => {
            let sent: Button = from_value(row).unwrap_or_default();
            ButtonForm::of(state, sent, &edited.tags)
        }
    };
    Some((button, edited))
}

/// One of the questions `rows`, or another, and what it is drawn with.
pub fn one_question(
    list: &str,
    button: String,
    which: Which,
    rows: &[Value],
) -> (QuestionForm, ButtonLimits) {
    let (state, row) = match which {
        Which::New => (RowState::added(list), None),
        Which::At(at) => {
            let row = rows.get(at);
            let id = row.and_then(|row| row["id"].as_str()).unwrap_or_default();
            (RowState::of(list, id), row.cloned())
        }
        Which::Sent(row, state) => (state, Some(row)),
    };
    let settings = row.and_then(|row| from_value(row).ok()).unwrap_or_default();
    let question = QuestionForm {
        state,
        button,
        settings,
    };
    (question, BUTTON_LIMITS)
}

fn slow_mode(seconds: i64) -> String {
    let (name, count) = match seconds {
        0 => return text("tp_slowmode_off"),
        3600.. => ("tp_hours", seconds / 3600),
        60.. => ("tp_minutes", seconds / 60),
        _ => ("at_seconds", seconds),
    };
    text_with(name, &[("count", &count.to_string())])
}

fn status(panel: &Panel, channel: &str) -> String {
    let place = if panel.message_id.is_some() {
        text_with("tp_status_published", &[("channel", channel)])
    } else {
        text("tp_status_unpublished")
    };
    if panel.is_draft {
        return place;
    }
    let threads = text_with(
        "tp_stats",
        &[
            ("open", &number(panel.stats.open)),
            ("total", &number(panel.stats.total)),
        ],
    );
    format!("{place} · {threads}")
}
