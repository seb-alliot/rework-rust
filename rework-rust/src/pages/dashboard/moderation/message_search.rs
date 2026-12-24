//! `/dashboard/{guild_id}/message-search`: the messages the bot recorded, and
//! what it records. The search is in the address.
use chrono_tz::Tz;
use runique::{
    axum::extract::rejection::{PathRejection, QueryRejection},
    http::request::Request as Page,
    prelude::{
        serde_json::{self, json},
        *,
    },
    success,
};
use urlencoding::encode;

use crate::pages::dashboard::{
    layout::page_frame,
    moderation::answers::from_bot,
    shared::{
        discord_text::{Piece, mentioned_members, pieces_naming},
        form_choices::{self, Choice, SelectOption, keeping},
        htmx_forms::{check_action, is_from_htmx, refused, saved, saying},
        measures::PageTab,
        member_visit::{OwnVisit, Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, day_and_time, number, text, text_with, texts},
    },
};
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{format::is_discord_id, response::Failure},
    entities::guild,
    formulaires::message_logs::RecordingSettings,
    guild::message_logs::{self, Search},
};

const TEMPLATE: &str = "pages/dashboard/moderation/message_search.html";
/// What the tabs, the filters and the buttons change, for htmx.
const PART: &str = "pages/dashboard/moderation/_message_search_content.html";
const PATH: &str = "/message-search";
const SETTINGS: &str = "settings";
const PAGE_SIZE: u32 = 50;
/// Under it, the page says that the recording has just begun.
const FEW_MESSAGES: i64 = 50;

const TEXTS: &[&str] = &[
    "common_cancel",
    "common_error_occurred",
    "common_reason_no_permission",
    "common_save",
    "ms_all_channels",
    "ms_author_id",
    "ms_author_type",
    "ms_collect_started_desc",
    "ms_collect_started_title",
    "ms_deleted_badge",
    "ms_delete_aria",
    "ms_delete_history_title",
    "ms_edited",
    "ms_empty_disabled",
    "ms_empty_just_started",
    "ms_empty_no_match",
    "ms_enable_logging",
    "ms_filter_channel",
    "ms_filters_btn",
    "ms_ignored_channels_help",
    "ms_ignored_channels_saved",
    "ms_include_deleted",
    "ms_indexing_failed",
    "ms_indexing_in_progress",
    "ms_load_more",
    "ms_logging_label",
    "ms_logging_recent_notice",
    "ms_no_message_title",
    "ms_page_desc",
    "ms_page_title",
    "ms_reset_filters",
    "ms_search_placeholder",
    "ms_sort_label",
    "ms_tab_search",
    "ms_with_attachments",
];

#[derive(Default, Deserialize)]
pub struct AskedTab {
    tab: Option<String>,
}

/// Under the names the API gives them.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    q: String,
    channel_id: String,
    author_id: String,
    is_bot: String,
    order: String,
    has_attachment: Option<String>,
    include_deleted: Option<String>,
    offset: Option<u32>,
}

/// What `guild::message_logs::found` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    messages: Vec<Message>,
    total: i64,
    total_capped: bool,
    has_more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    channel_id: String,
    channel_name: String,
    message_id: String,
    author_id: String,
    author_name: String,
    author_avatar: Option<String>,
    is_bot: bool,
    content: String,
    attachments: Option<Vec<Attachment>>,
    created_at: DateTime<Utc>,
    edited_at: Option<DateTime<Utc>>,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attachment {
    name: Option<String>,
    url: String,
    content_type: Option<String>,
}

#[derive(Deserialize)]
struct Channels {
    channels: Vec<Channel>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Channel {
    channel_id: String,
    channel_name: String,
    count: i64,
}

/// What `guild::message_logs::state` gives.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Recording {
    total: i64,
    enabled: bool,
    retention_days: i64,
    status: Option<Indexing>,
}

/// The reading of the messages sent before the recording was turned on.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Indexing {
    status: String,
    error: Option<String>,
    scraped_channels_count: i64,
    total_channels_count: i64,
    scraped_messages_count: i64,
    current_channel_name: String,
}

/// What `pages/dashboard/moderation/message_search.html` shows.
#[derive(Serialize)]
struct SearchPage {
    may_manage: bool,
    address: String,
    /// The page as it is shown, and what its buttons add to their address.
    here: String,
    query: String,
    tabs: Vec<PageTab>,
    /// `false` when it is closed to the member.
    is_answered: bool,
    is_on: bool,
    is_empty: bool,
    has_few: bool,
    indexing: Option<Progress>,
    failure: Option<String>,
    form: Option<Form>,
    settings: Option<Settings>,
    text: Texts,
}

#[derive(Serialize)]
struct Progress {
    text: String,
    facts: Vec<String>,
}

#[derive(Serialize)]
struct Settings {
    label: String,
    recorded: String,
    form: RecordingSettings,
    action: String,
}

#[derive(Serialize)]
struct Form {
    query: String,
    author_id: String,
    channels: Vec<SelectOption>,
    authors: Vec<SelectOption>,
    orders: Vec<SelectOption>,
    has_attachment: bool,
    include_deleted: bool,
    /// How many of them are in use.
    filters: usize,
    found: String,
    messages: Vec<Shown>,
    next: Option<String>,
}

#[derive(Serialize)]
struct Shown {
    id: String,
    channel: String,
    /// The message in Discord, unless it was deleted.
    href: Option<String>,
    author: String,
    author_href: Option<String>,
    avatar_url: Option<String>,
    date: String,
    is_edited: bool,
    is_deleted: bool,
    content: Vec<Piece>,
    images: Vec<File>,
    files: Vec<File>,
}

#[derive(Serialize)]
struct File {
    name: String,
    url: String,
}

pub async fn message_search(
    Extension(engine): Extension<AEngine>,
    tab: Result<Path<AskedTab>, PathRejection>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let in_settings = match tab.ok().and_then(|Path(AskedTab { tab })| tab).as_deref() {
        None => false,
        Some(SETTINGS) if visit.member.access.can_manage_settings() => true,
        Some(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, in_settings, asked, None).await
}

/// `POST /message-search/settings`: how long the messages are kept, and the
/// channels left out.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    message_logs::check_settings(&engine.db, &visit.member).await?;
    if request.get_path("tab") != Some(SETTINGS) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let form = settings_form(&request, &visit).await?;
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => form.save(&engine.db).await,
        Err(form) => Err(form),
    };
    let is_htmx = is_from_htmx(&request.headers);
    match sent {
        Err(form) => {
            let asked = Asked::default();
            show(&engine, &visit, request, true, asked, Some(form)).await
        }
        Ok(form) => {
            forget_server_at_once(&engine, visit.guild_id()).await;
            if is_htmx {
                let asked = Asked::default();
                let part = show(&engine, &visit, request, true, asked, Some(form)).await?;
                return Ok(saved(part));
            }
            success!(request.notices => text("ms_ignored_channels_saved"));
            Ok(Redirect::to(&settings_address(visit.guild_id())).into_response())
        }
    }
}

/// `POST /message-search/recording/{state}`: `on`, which the bot does as it first
/// reads the messages already on Discord, or `off`. `?in=settings`: the tab the
/// button is in.
pub async fn switch_recording(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    message_logs::check_settings(&engine.db, &visit.member).await?;
    check_action(&request).await?;
    let Query(asked) = asked.unwrap_or_default();
    let in_settings = request.get_query("in") == Some(SETTINGS);
    let said = match request.get_path("state") {
        Some("on") => {
            let body = json!({ "enabled": true });
            let path = "/message-logs/config";
            if let Err(refusal) = visit.send_to_bot(Method::PATCH, path, &body).await {
                let page = address_of(visit.guild_id(), in_settings, &asked);
                return Ok(refused(&request, from_bot(refusal), &page).await);
            }
            "ms_logging_enabled"
        }
        Some("off") => {
            message_logs::turn_off(&engine, visit.guild_id()).await?;
            "ms_logging_disabled"
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    done(&engine, &visit, request, in_settings, asked, Some(said)).await
}

/// `POST /message-search/messages/{message_log_id}/delete`
pub async fn delete_message(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let id = request.get_path("message_log_id").unwrap_or_default();
    let deleted = match check_action(&request).await {
        Ok(()) => message_logs::delete(&engine, &visit.member, id).await,
        refusal => refusal,
    };
    if let Err(why) = deleted {
        let page = address_of(visit.guild_id(), false, &asked);
        return Ok(refused(&request, why, &page).await);
    }
    done(&engine, &visit, request, false, asked, None).await
}

/// The page once a button changed something: `said`, if any, says what.
async fn done(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    in_settings: bool,
    asked: Asked,
    said: Option<&str>,
) -> Result<Response, Failure> {
    let said = said.map(text);
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        let page = address_of(visit.guild_id(), in_settings, &asked);
        return Ok(Redirect::to(&page).into_response());
    }
    let part = show(engine, visit, request, in_settings, asked, None).await?;
    Ok(match said {
        Some(said) => saying(part, &said),
        None => part,
    })
}

/// The page, or its part for htmx. `sent`: the settings as they were sent.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    in_settings: bool,
    asked: Asked,
    sent: Option<RecordingSettings>,
) -> Result<Response, Failure> {
    let may_manage = visit.member.access.can_manage_settings();
    let (shell, recording, zone, places) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        recording(engine, visit),
        visit.timezone(engine),
        async {
            form_choices::writable_channels(visit)
                .await
                .unwrap_or_default()
        },
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (zone, recording) = (zone?, recording?);
    let id = visit.guild_id();
    let mut page = SearchPage {
        may_manage,
        address: link_to(id, PATH),
        here: address_of(id, in_settings, &asked),
        query: asked.here(),
        tabs: Vec::new(),
        is_answered: recording.is_some(),
        is_on: false,
        is_empty: false,
        has_few: false,
        indexing: None,
        failure: None,
        form: None,
        settings: None,
        text: texts(TEXTS),
    };
    if may_manage {
        let tab = |href, label, active| PageTab {
            label: text(label),
            icon: "",
            href,
            active,
        };
        page.tabs = vec![
            tab(link_to(id, PATH), "ms_tab_search", !in_settings),
            tab(settings_address(id), "ms_tab_settings", in_settings),
        ];
    }
    if let Some(recording) = recording {
        page.is_on = recording.enabled;
        page.is_empty = recording.total == 0;
        page.has_few = recording.total < FEW_MESSAGES;
        page.indexing = recording.progress();
        page.failure = recording
            .status
            .as_ref()
            .filter(|status| status.status == "FAILED")
            .map(|status| {
                let error = status.error.as_deref().unwrap_or_default();
                text_with("ms_indexing_error", &[("error", error)])
            });
        if in_settings {
            let form = match sent {
                Some(form) => form,
                None => settings_form(&request, visit).await?,
            };
            page.settings = Some(recording.settings(form, settings_address(id)));
        } else {
            let form = search(engine, visit, asked, &places, &page.address, &zone);
            page.form = Some(form.await?);
        }
    }
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "search", &page))
}

fn settings_address(guild_id: &str) -> String {
    link_to(guild_id, &format!("{PATH}/{SETTINGS}"))
}

/// The page as it is shown.
fn address_of(guild_id: &str, in_settings: bool, asked: &Asked) -> String {
    if in_settings {
        return settings_address(guild_id);
    }
    format!("{}?{}", link_to(guild_id, PATH), asked.here())
}

/// The settings as they were sent, or else as they were last saved.
async fn settings_form(request: &Page, visit: &Visit) -> Result<RecordingSettings, DbErr> {
    let row = guild::Entity::find_by_id(visit.guild_id())
        .one(request.db())
        .await?;
    let mut form = match &row {
        Some(row) => RecordingSettings::from_model(request, RecordingSettings::NAME, row),
        None => request.form(RecordingSettings::NAME),
    };
    let ignored = row
        .and_then(|row| row.message_logging_ignored_channels)
        .unwrap_or_default();
    let kept: Vec<_> = ignored.iter().cloned().map(Some).collect();
    let channels = form_choices::writable_channels(visit).await;
    let channels = keeping(
        channels.unwrap_or_default(),
        &kept.iter().collect::<Vec<_>>(),
        "#",
    );
    form.offer(channels.into_iter().map(|c| (c.id, c.name)).collect());
    if !form.is_submitted() {
        form.add_value(RecordingSettings::IGNORED, &ignored.join(","));
    }
    Ok(form)
}

/// What the server records; `None` when it is closed to the member.
async fn recording(engine: &AEngine, visit: &Visit) -> Result<Option<Recording>, Failure> {
    match message_logs::check_read(&engine.db, &visit.member).await {
        Err(Failure::Refused(..)) => return Ok(None),
        checked => checked?,
    }
    let state = message_logs::state(&engine.db, visit.guild_id()).await?;
    Ok(Some(serde_json::from_value(state)?))
}

async fn search(
    engine: &AEngine,
    visit: &Visit,
    asked: Asked,
    places: &[Choice],
    address: &str,
    zone: &Tz,
) -> Result<Form, Failure> {
    let query = asked.query();
    let offset = asked.offset.unwrap_or_default();
    let (db, guild_id) = (&engine.db, visit.guild_id());
    let wanted = asked.search(offset);
    let (found, channels, roles) = tokio::join!(
        message_logs::found(db, guild_id, &wanted),
        message_logs::channels(db, guild_id, ""),
        async { form_choices::roles(visit).await.unwrap_or_default() },
    );
    let found: Found = serde_json::from_value(found?)?;
    let Channels { channels } = serde_json::from_value(channels?)?;
    let mentioned: Vec<_> = found
        .messages
        .iter()
        .flat_map(|message| mentioned_members(&message.content))
        .collect();
    let names: HashMap<_, _> = form_choices::members(visit, &mentioned)
        .await
        .into_iter()
        .map(|(id, member)| (id, format!("@{}", member.display_name)))
        .chain(
            places
                .iter()
                .chain(&roles)
                .map(|place| (place.id.clone(), place.name.clone())),
        )
        .collect();
    let count = number(found.total);
    let count = if found.total_capped {
        format!("{count}+")
    } else {
        count
    };
    Ok(Form {
        filters: asked.filters(),
        found: text_with("ms_results_count", &[("count", &count)]),
        next: found
            .has_more
            .then(|| format!("{address}?{query}offset={}", offset + PAGE_SIZE)),
        channels: std::iter::once(SelectOption::of(
            "",
            "ms_all_channels",
            asked.channel_id.is_empty(),
        ))
        .chain(channels.into_iter().map(|channel| SelectOption {
            label: format!("#{} ({})", channel.channel_name, number(channel.count)),
            picked: channel.channel_id == asked.channel_id,
            value: channel.channel_id,
        }))
        .collect(),
        authors: [
            ("", "ms_authors_all"),
            ("false", "ms_humans_only"),
            ("true", "ms_bots_only"),
        ]
        .map(|(value, name)| SelectOption::of(value, name, value == asked.is_bot))
        .into(),
        orders: [("", "ms_newer_first"), ("asc", "ms_older_first")]
            .map(|(value, name)| SelectOption::of(value, name, value == asked.order))
            .into(),
        has_attachment: asked.has_attachment.is_some(),
        include_deleted: asked.include_deleted.is_some(),
        query: asked.q,
        author_id: asked.author_id,
        messages: found
            .messages
            .into_iter()
            .map(|message| message.shown(visit.guild_id(), &names, zone))
            .collect(),
    })
}

impl Asked {
    fn search(&self, offset: u32) -> Search {
        let id = |id: &str| {
            let id = Some(id.trim()).filter(|id| is_discord_id(id));
            id.unwrap_or_default().to_string()
        };
        let checked = |box_: &Option<String>| box_.as_ref().map_or("", |_| "true").to_string();
        Search {
            q: self.q.clone(),
            channel_id: id(&self.channel_id),
            author_id: id(&self.author_id),
            is_bot: self.is_bot.clone(),
            has_attachment: checked(&self.has_attachment),
            include_deleted: checked(&self.include_deleted),
            order: self.order.clone(),
            limit: PAGE_SIZE.to_string(),
            offset: offset.to_string(),
            ..Default::default()
        }
    }

    /// The page's own address, after its `?`: the search, and how far it is.
    fn here(&self) -> String {
        let offset = self.offset.filter(|offset| *offset > 0);
        let offset = offset.map(|offset| format!("offset={offset}"));
        format!("{}{}", self.query(), offset.unwrap_or_default())
    }

    /// The search in the page's own address: `q=…&`.
    fn query(&self) -> String {
        let mut query = String::new();
        let mut add = |name: &str, value: &str| {
            if !value.is_empty() {
                query.push_str(&format!("{name}={}&", encode(value)));
            }
        };
        add("q", self.q.trim());
        for (name, id) in [
            ("channelId", self.channel_id.trim()),
            ("authorId", self.author_id.trim()),
        ] {
            add(name, if is_discord_id(id) { id } else { "" });
        }
        add("isBot", &self.is_bot);
        add("order", &self.order);
        for (name, box_) in [
            ("hasAttachment", &self.has_attachment),
            ("includeDeleted", &self.include_deleted),
        ] {
            add(name, box_.as_ref().map_or("", |_| "true"));
        }
        query
    }

    fn filters(&self) -> usize {
        [
            !self.channel_id.is_empty(),
            !self.author_id.trim().is_empty(),
            !self.is_bot.is_empty(),
            !self.order.is_empty(),
            self.has_attachment.is_some(),
            self.include_deleted.is_some(),
        ]
        .into_iter()
        .filter(|used| *used)
        .count()
    }
}

impl Recording {
    fn progress(&self) -> Option<Progress> {
        let status = self
            .status
            .as_ref()
            .filter(|status| status.status == "IN_PROGRESS")?;
        let channel = Some(status.current_channel_name.as_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("…");
        Some(Progress {
            text: text_with(
                "ms_indexing_desc",
                &[("days", &self.retention_days.to_string())],
            ),
            facts: vec![
                format!("{} #{channel}", text("ms_current_channel")),
                format!(
                    "{} {} / {}",
                    text("ms_channels_scraped"),
                    status.scraped_channels_count,
                    status.total_channels_count
                ),
                format!(
                    "{} {}",
                    text("ms_messages_imported"),
                    number(status.scraped_messages_count)
                ),
            ],
        })
    }

    fn settings(self, form: RecordingSettings, action: String) -> Settings {
        let state = if self.enabled {
            "common_enabled"
        } else {
            "common_disabled"
        };
        Settings {
            label: format!("{} {}", text("ms_logging_label"), text(state)),
            recorded: text_with("ms_messages_recorded", &[("count", &number(self.total))]),
            form,
            action,
        }
    }
}

impl Message {
    fn shown(self, guild_id: &str, names: &HashMap<String, String>, zone: &Tz) -> Shown {
        let (images, files): (Vec<_>, Vec<_>) = self
            .attachments
            .unwrap_or_default()
            .into_iter()
            .filter(|file| file.url.starts_with("https://"))
            .partition(|file| {
                file.content_type
                    .as_deref()
                    .is_some_and(|kind| kind.starts_with("image/"))
            });
        let files_of = |files: Vec<Attachment>| -> Vec<_> {
            files
                .into_iter()
                .map(|file| File {
                    name: file.name.unwrap_or_else(|| "file".to_string()),
                    url: file.url,
                })
                .collect()
        };
        Shown {
            channel: format!("#{}", self.channel_name),
            href: self.deleted_at.is_none().then(|| {
                format!(
                    "https://discord.com/channels/{guild_id}/{}/{}",
                    self.channel_id, self.message_id
                )
            }),
            author_href: (!self.is_bot)
                .then(|| link_to(guild_id, &format!("/members/{}", self.author_id))),
            avatar_url: self
                .author_avatar
                .filter(|avatar| avatar.starts_with("https://")),
            author: self.author_name,
            date: day_and_time(&self.created_at, zone),
            is_edited: self.edited_at.is_some(),
            is_deleted: self.deleted_at.is_some(),
            content: pieces_naming(&self.content, names),
            images: files_of(images),
            files: files_of(files),
            id: self.id,
        }
    }
}
